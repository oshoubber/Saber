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

    pub fn loading(self, glass: &Arc<Glass>, painter: &Painter, elapsed: f32, alpha: f32) {
        let padding = 1.5;
        glass.paint(
            painter,
            Rect::from_center_size(self.bounds.center(), self.bounds.size() * padding),
            // Negative hover selects the separate loading choreography.
            [-Self::WIDTH * padding, Self::SPACING, alpha, -1.],
            Color32::WHITE,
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
            Color32::WHITE,
            elapsed,
        );
    }
}

pub struct Glass {
    program: glow::Program,
    vao: glow::VertexArray,

    accent: Option<glow::UniformLocation>,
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
            Color32::WHITE,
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
            let get = |s| gl.get_uniform_location(program, s);
            Ok(Arc::new(Self {
                program,
                vao,
                window: get("windowSize"),
                pane: get("pane"),
                style: get("style"),
                accent: get("accent"),
            }))
        }
    }
    pub fn destroy(&self, gl: &glow::Context) {
        // SAFETY: on_exit owns the same context and no further draws can occur.
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
        }
    }
    pub fn paint(
        self: &Arc<Self>,
        p: &Painter,
        r: Rect,
        style: [f32; 4],
        accent: Color32,
        ray_time: f32,
    ) {
        let [radius, amount, opacity, matte] = style;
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
                    gl.uniform_4_f32(g.style.as_ref(), radius, amount, opacity, matte);
                    gl.uniform_3_f32(
                        g.accent.as_ref(),
                        accent.r() as f32 / 255.,
                        accent.g() as f32 / 255.,
                        accent.b() as f32 / 255.,
                    );
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
            })),
        });
    }
}
