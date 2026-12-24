use eframe::{
    egui::*,
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::Arc;

/// The extended silhouette stays fixed throughout hover and compression.
/// This keeps the click target stable even at the outer edge of a plate.
#[derive(Clone, Copy)]
pub struct Crystal {
    pub bounds: Rect,
}
impl Crystal {
    const WIDTH: f32 = 280.;
    const SPACING: f32 = 32.;

    pub fn loading(
        self,
        glass: &Arc<Glass>,
        painter: &Painter,
        elapsed: f32,
        alpha: f32,
        matte: f32,
    ) {
        let padding = 1.5;
        glass.paint(
            painter,
            Rect::from_center_size(self.bounds.center(), self.bounds.size() * padding),
            // Negative hover selects the separate loading choreography.
            [-Self::WIDTH * padding, Self::SPACING, alpha, -1.],
            matte,
            elapsed,
        );
    }

    pub fn contains(self, point: Pos2) -> bool {
        if !self.bounds.contains(point) {
            return false;
        }
        let p = (point - self.bounds.center()) * (Self::WIDTH / self.bounds.width());
        let x = p.x * 0.577_350_26;
        (0..3).rev().any(|layer| {
            let y = p.y - 35. + layer as f32 * Self::SPACING;
            [0., 9.].into_iter().any(|offset| {
                let q = vec2(y + x - offset, y - x - offset).abs() - Vec2::splat(68. - 15.);
                q.max(Vec2::ZERO).length_sq() <= 15. * 15.
            })
        })
    }
    pub fn paint(
        self,
        glass: &Arc<Glass>,
        painter: &Painter,
        hover: f32,
        pressure: f32,
        elapsed: f32,
        matte: f32,
    ) {
        // Give the glow room outside the hit area without scaling the artwork.
        let padding = 1.5;
        let canvas = Rect::from_center_size(self.bounds.center(), self.bounds.size() * padding);
        glass.paint(
            painter,
            canvas,
            [
                -Self::WIDTH * padding,
                Self::SPACING - 12. * pressure,
                1.,
                hover,
            ],
            matte,
            elapsed,
        );
    }
}

pub struct Glass {
    program: glow::Program,
    vao: glow::VertexArray,

    backdrop: glow::Texture,
    capture: Option<glow::UniformLocation>,
    finish: Option<glow::UniformLocation>,
    window: Option<glow::UniformLocation>,
    pane: Option<glow::UniformLocation>,
    style: Option<glow::UniformLocation>,
}
const VERTEX: &str = r#"#version 330 core
void main() {
    vec2 xy=vec2(gl_VertexID==1 ? 3.0 : -1.0, gl_VertexID==2 ? 3.0 : -1.0);
    gl_Position=vec4(xy,0.,1.);
}"#;
fn link(gl: &glow::Context, fragment: &str) -> Result<glow::Program, String> {
    // SAFETY: Called during initialization with the current rendering context.
    unsafe {
        let program = gl.create_program()?;
        for (kind, src) in [
            (glow::VERTEX_SHADER, VERTEX),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let s = gl
                .create_shader(kind)
                .inspect_err(|_| gl.delete_program(program))?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                let err = gl.get_shader_info_log(s);
                gl.delete_shader(s);
                gl.delete_program(program);
                return Err(err);
            }
            gl.attach_shader(program, s);
            gl.delete_shader(s);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            let err = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(err);
        }

        Ok(program)
    }
}

impl Glass {
    pub fn aura(
        self: &Arc<Self>,
        painter: &Painter,
        center: Pos2,
        width: f32,
        elapsed: f32,
        opacity: f32,
        spread: f32,
    ) {
        // Zero spacing selects the light-only pass. Its canvas is independent
        // of the plates so the halo can expand after they have faded away.
        let canvas = Rect::from_center_size(center, vec2(2.8, 2.32) * width);
        self.paint(
            painter,
            canvas,
            [-Crystal::WIDTH * 2.8, 0., opacity, spread],
            0.,
            elapsed,
        );
    }

    pub fn create(gl: &glow::Context) -> Result<Arc<Self>, String> {
        // SAFETY: eframe has made this GL context current for setup.
        unsafe {
            let program = link(gl, include_str!("glass.glsl"))?;
            let vao = gl
                .create_vertex_array()
                .inspect_err(|_| gl.delete_program(program))?;
            let backdrop = gl.create_texture().inspect_err(|_| {
                gl.delete_vertex_array(vao);
                gl.delete_program(program);
            })?;
            let previous = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            gl.bind_texture(glow::TEXTURE_2D, Some(backdrop));
            for (param, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, previous);
            let get = |s| gl.get_uniform_location(program, s);
            Ok(Arc::new(Self {
                program,
                vao,
                window: get("windowSize"),
                pane: get("pane"),
                style: get("style"),
                backdrop,
                capture: get("capture"),
                finish: get("finish"),
            }))
        }
    }
    pub fn destroy(&self, gl: &glow::Context) {
        // SAFETY: on_exit owns the same context and no further draws can occur.
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
            gl.delete_texture(self.backdrop);
        }
    }
    pub fn paint(
        self: &Arc<Self>,
        p: &Painter,
        r: Rect,
        style: [f32; 4],
        matte: f32,
        ray_time: f32,
    ) {
        let [radius, amount, opacity, motion] = style;
        let g = self.clone();
        p.add(PaintCallback {
            rect: r,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let [w, h] = info.screen_size_px.map(|s| s as f32);
                let v = info.viewport_in_pixels();
                // SAFETY: egui_glow runs this callback with the owning context
                // current and restores its own program and bindings on return.
                unsafe {
                    gl.use_program(Some(g.program));
                    gl.bind_vertex_array(Some(g.vao));
                    gl.uniform_4_f32(g.window.as_ref(), w, h, info.pixels_per_point, ray_time);
                    gl.uniform_4_f32(
                        g.pane.as_ref(),
                        v.left_px as f32,
                        v.from_bottom_px as f32,
                        v.width_px as f32,
                        v.height_px as f32,
                    );
                    gl.uniform_4_f32(g.style.as_ref(), radius, amount, opacity, motion);
                    gl.uniform_1_f32(g.finish.as_ref(), matte);
                    // egui_glow selects texture unit zero. Snapshot at draw time,
                    // after earlier layers (including mpv), before our own labels.
                    // The light field and standalone halo never sample the scene.
                    if amount > 0. {
                        let Some([x, y, width, height]) = capture_bounds(
                            info.screen_size_px,
                            [v.left_px, v.from_bottom_px, v.width_px, v.height_px],
                            info.pixels_per_point,
                        ) else {
                            return;
                        };
                        gl.bind_texture(glow::TEXTURE_2D, Some(g.backdrop));
                        gl.copy_tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGBA8,
                            x,
                            y,
                            width,
                            height,
                            0,
                        );
                        let level = (1. + 20. * matte * info.pixels_per_point).log2().ceil() as i32;
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, level);
                        if level > 0 {
                            gl.generate_mipmap(glow::TEXTURE_2D);
                        }
                        gl.uniform_4_f32(
                            g.capture.as_ref(),
                            x as f32,
                            y as f32,
                            width as f32,
                            height as f32,
                        );
                    }
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    if amount > 0. {
                        gl.bind_texture(glow::TEXTURE_2D, None);
                    }
                }
            })),
        });
    }
}

// OpenGL uses physical pixels from the bottom left. Leave a guard band for
// the blur and refracted rim without ever copying outside the window.
fn capture_bounds(
    [w, h]: [u32; 2],
    [x, y, width, height]: [i32; 4],
    scale: f32,
) -> Option<[i32; 4]> {
    let pad = (48. * scale).ceil() as i32;
    let left = (x - pad).max(0);
    let bottom = (y - pad).max(0);
    let right = (x + width + pad).min(w as i32);
    let top = (y + height + pad).min(h as i32);
    (right > left && top > bottom).then_some([left, bottom, right - left, top - bottom])
}

#[cfg(test)]
mod tests {
    use super::capture_bounds;

    #[test]
    fn capture_extends_in_physical_pixels_and_clips_at_window_edges() {
        assert_eq!(
            capture_bounds([900, 700], [100, 90, 200, 100], 1.25),
            Some([40, 30, 320, 220])
        );
        assert_eq!(
            capture_bounds([900, 700], [-10, 4, 930, 400], 1.5),
            Some([0, 0, 900, 476])
        );
        assert_eq!(
            capture_bounds([900, 700], [850, 670, 100, 100], 1.),
            Some([802, 622, 98, 78])
        );
        assert_eq!(capture_bounds([0, 0], [0, 0, 20, 20], 2.), None);
    }
}
