#version 330 core
uniform vec4 windowSize, pane, style;
uniform sampler2D scene;
uniform vec4 capture;
uniform float finish;
out vec4 color;
float box(vec2 p,vec2 b,float r){
    vec2 q=abs(p)-b+r;
    return length(max(q,vec2(0)))+min(max(q.x,q.y),0.)-r;
}
float edge(float d,float k){return exp2(-abs(d)/k);}
float noise(vec2 p) {
    vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
// Sample the actual rendered scene in framebuffer coordinates. Clear uses
// a single sharp tap. Higher finishes widen a tent over adjacent mip levels.
vec3 throughGlass(vec2 offset) {
    vec2 coord=(gl_FragCoord.xy-capture.xy+offset*windowSize.z)/capture.zw;
    if(finish==0.) return textureLod(scene,coord,0.).rgb;
    float spread=20.*finish*windowSize.z;
    float level=log2(1.+spread);
    vec2 stepUV=spread/capture.zw;
    vec3 sum=vec3(0.);
    for(int y=-1;y<=1;y++){
        for(int x=-1;x<=1;x++){
            float weight=float((2-abs(x))*(2-abs(y)));
            sum+=weight*textureLod(scene,coord+vec2(x,y)*stepUV,level).rgb;
        }
    }
    return sum/16.;
}
// Projection of the glass plates.
vec2 plane(vec2 p,float z){return vec2(p.y+z)+vec2(1.,-1.)*p.x*.57735027;}
const vec3 ice=vec3(.81,.896,1.);
const vec3 silver=vec3(.91,.95,1.);

// A pair of broad, overlapping lobes per side. Their widths grow with
// distance from the offscreen source, so no sharp shafts reach the center.
float softFan(vec2 p,float phase) {
    float t=windowSize.w;
    float sway=sin(.81*t+phase);
    float drift=sin(.49*t+phase*1.87);
    float x=max(p.x,0.);
    float y=p.y-.023*drift;
    float axis=-.285+.19*sway+.088*drift;
    float spread=.202+.044*cos(.67*t+phase);
    float width=.019+.132*x;
    float a=(y-x*(axis+spread))/width;
    float b=(y-x*(axis-spread))/(1.14*width);
    float blend=.5+.23*sin(1.12*t+phase+.4*drift);
    float fan=mix(exp(-b*b),exp(-a*a),blend);
    float reach=exp(-7.9*x*x-.73*x);
    float mist=(y-.47*axis*x)/(.155+.28*x);
    float halo=exp(-mist*mist-17.*x*x);
    return .155*halo+.43*reach*fan;
}
vec3 field(vec2 uv){
    float aspect=clamp(windowSize.y/windowSize.x,.48,.91);
    vec2 left=vec2(uv.x+.112,(uv.y-.675)*aspect);
    vec2 right=vec2(1.112-uv.x,(uv.y-.655)*aspect);
    float light=softFan(left,.44)+softFan(right,3.02);
    vec3 hue=mix(vec3(.72,.80,.95),vec3(.96,.976,1.),smoothstep(.03,.40,light));
    return vec3(.031,.036,.046)+hue*light+vec3((noise(gl_FragCoord.xy)-.5)*.0054);
}
float tri(vec2 p){
    // Signed distance to the bevelled play mark.
    p.x+=11.;
    vec2 a=vec2(0.,-29.),b=vec2(48.,0.),c=vec2(0.,29.);
    vec2 e=b-a,t=p-a;
    float d=length(t-e*clamp(dot(t,e)/dot(e,e),0.,1.));
    e=c-b;t=p-b;
    d=min(d,length(t-e*clamp(dot(t,e)/dot(e,e),0.,1.)));
    d=min(d,length(p-vec2(0.,clamp(p.y,-29.,29.))));
    return (p.x>0. && abs(p.y)<29.-p.x*29./48.? -d:d)-2.;
}
// Pressure changes the spacing. Hover affects only light.
vec4 crystal(vec2 pos,float spacing,float aa){
    vec2 p=pos*vec2(1.,-1.);
    float hover=max(style.w,0.);
    // The steady landing clock drives light only. Let overlapping patches of
    // light travel around the stack even when the pointer is perfectly still.
    float time=windowSize.w;
    float wash=0.;
    float breath=0.;
    if(hover>0.){
        vec2 dir=p*inversesqrt(dot(p,p)+280.);
        float drift=dot(dir,vec2(cos(time*1.66),sin(time*1.66)));
        float turn=dot(dir,vec2(cos(time*1.13),-sin(time*1.13)));
        wash=.52*drift*drift+.48*(.5+.5*turn);
        breath=.5+.5*sin(time*2.6+.7*turn);
    }
    float glow=exp(-dot(p*vec2(.010,.014),p*vec2(.010,.014)));
    vec4 outp=vec4(ice*.13,.18)*glow;
    float silhouette=1e3;
    // The loading phase travels through the actual glass layers from bottom
    // to top. A zero clock leaves the interactive stack completely still.
    float clock=style.w<0. ? time : 0.;
    vec3 behind=throughGlass(-pos*.028);
    float active=smoothstep(0.,.14,clock);
    float light=0.;
    for(int i=0;i<3;i++){
        float f=float(i);
        float wave=.5-.5*cos(clock*7.9-f*1.24);
        float pulse=active*wave*wave;
        light=max(light,pulse);
        float z=-35.+f*spacing+active*(wave*14.-6.);
        vec2 u=plane(p,z);
        float top=box(u,vec2(68.),15.);
        float bottom=box(u-vec2(9.),vec2(68.),15.);
        float outer=min(top,bottom);
        silhouette=min(silhouette,outer);
        float side=sin(.035*p.x+.1*f);
        float front=exp(-abs(p.x)/17.);
        float l=exp(-abs(p.x+76.)/16.)+exp(-abs(p.x-85.)/7.)+.55*front;
        vec3 wall=ice*(.16+.19*side+.42*l)+silver*edge(outer+1.,1.2)*.67;
        vec3 face=ice*(.20+.012*f-.0016*u.y+side*.09+.08*l)+outp.rgb*.48;
        face+=silver*(.22*exp(-abs(u.x-u.y*.35+40.)/22.)+.18*edge(top+4.,2.));
        face+=silver*edge(top+.7,.84)*.78;
        face+=silver*edge(top+10.,.62)*.26;
        face+=ice*.42*exp(-abs(top+7.)/16.)*l;
        face+=silver*hover*((.065+.14*wash)*edge(top+2.,3.)+.025);
        wall+=ice*hover*(.04+.08*wash)*l;
        float sweep=abs(u.x+.35*u.y-92.*sin(clock*6.-f*.67));
        face+=silver*pulse*(.105+.35*edge(top+3.,4.)+.17*edge(sweep,14.));
        wall+=ice*pulse*(.17+.1*l);
        // Let the scene pass through the stack once. The bevels and play
        // mark are on the front of the glass and always remain in focus.
        face+=behind*mix(.48,.14,finish)*smoothstep(0.,8.,-top);
        face=mix(face,ice*.42,finish*.22*smoothstep(0.,10.,-top));
        if(i==2){
            vec2 t=vec2(p.x,p.y+z+1.);
            t.y=(t.y-.055*t.x)*1.22;
            float mark=tri(t);
            float cut=abs(t.x+.37*t.y-6.)-3.;
            mark=max(mark,-cut);
            face*=1.-.49*exp(-abs(tri(t-vec2(0.,6.)))/7.);
            face+=ice*.28*edge(mark,7.);
            face=mix(face,silver*(1.08+.003*t.x),1.-smoothstep(-aa,aa,mark));
        }
        vec3 plate=mix(wall,face,1.-smoothstep(-aa,aa,top));
        outp=mix(outp,vec4(plate,1.),1.-smoothstep(-aa,aa,outer));
        outp.rgb+=silver*edge(outer,5.)*.072;
    }
    // A steady rim anchors a wider breathing glow. Hover is just the fade
    // envelope, so changing direction never restarts or reverses the light.
    float d=max(silhouette,0.);
    float width=23.+13.*breath+12.*wash;
    float mist=exp(-d*d/(width*width));
    float bloom=.21*exp(-d/12.)+mist*(.065+.16*wash+.045*breath);
    float radiance=(hover*bloom+.24*light*exp(-d/19.))*smoothstep(-1.,2.,silhouette);
    outp.rgb+=silver*radiance;
    return outp*(1.-smoothstep(167.,208.,abs(p.x)))*(1.-smoothstep(137.,182.,abs(p.y)));
}
// Silver light flows around the projected footprint of the stack. Keep its
// phase continuous through the video handoff, even on slow file opens.
vec4 aura(vec2 pos,float t,float spread){
    vec2 p=pos/vec2(122.,100.);
    vec2 q=p/(1.+.62*spread);
    vec2 axes=sqrt(q*q+vec2(.09));
    float d=mix(length(q),axes.x+axes.y-.30,.47);
    vec2 dir=q*inversesqrt(dot(q,q)+.08);
    float flow=dot(dir,vec2(cos(t*3.8),sin(t*3.8)));
    float shimmer=.75+.25*cos(5.3*t+q.x*1.9-q.y*2.2);
    float edgeLight=(d-.91-.07*flow)/(.24+.32*spread);
    float soft=exp(-d*d*.79);
    float glow=.27*soft*shimmer+.26*exp(-edgeLight*edgeLight)*(.60+.4*flow*flow);
    glow*=1.-smoothstep(2.1,3.15,length(p));
    return vec4(mix(ice,silver,shimmer)*glow,glow);
}
void main(){
    vec2 uv=gl_FragCoord.xy/windowSize.xy;
    float px=windowSize.z;
    vec2 size=pane.zw/px;
    vec2 local=(gl_FragCoord.xy-pane.xy)/px;
    vec2 p=local-size*.5;
    if(style.x < -1.5){
        float k=-style.x/size.x;
        if(style.y==0.){
            color=aura(p*k,windowSize.w,style.w)*style.z;
            return;
        }
        color=crystal(p*k,style.y,k*.7/px)*style.z;return;
    }
    float radius=min(abs(style.x),min(size.x,size.y)*.5);
    float sd=box(p,size*.5,radius);
    float coverage=1.-smoothstep(-.65,.65,sd*px);
    if(coverage<.001)discard;
    if(style.y<0.){
        vec3 bg=field(uv)*(-style.y);
        bg+=vec3(.22)*edge(sd*px+.45,.72);
        color=vec4(bg,1.)*coverage;return;
    }
    vec2 dir=clamp(p/(0.5*size),-1.,1.);
    float bevel=exp(min(0.,sd)/max(3.,radius*.55));
    vec3 trans=throughGlass(dir*vec2(9.,12.)*bevel);
    // Compress bright highlights behind labels without washing out shadows.
    trans/=1.+.95*max(trans.r,max(trans.g,trans.b));
    vec3 frost=mix(vec3(.063,.072,.091),vec3(.16,.172,.19),finish);
    vec3 face=mix(trans,frost,.23+.51*finish);
    float edged=exp(-abs(sd*px+.62)*1.4);
    float shine=pow(clamp(.5+dot(dir,vec2(-.25,.25)),0.,1.),3.);
    face+=vec3(.036)*shine;
    face+=vec3(.935)*(edged*(.22+.55*shine)+bevel*.058);
    color=vec4(face,1.)*coverage*style.z;
}
