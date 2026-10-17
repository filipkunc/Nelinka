struct Frame {size:vec2<f32>,padding:vec2<f32>};
@group(0) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(0) var art:texture_2d<f32>;
@group(1) @binding(1) var linear:sampler;
struct Water {time_kind:vec4<f32>,water:vec4<f32>,viewport:vec4<f32>,ripples:array<vec4<f32>,4>,padding:vec4<f32>};
@group(2) @binding(0) var<uniform> w:Water;
struct Out {@builtin(position) position:vec4<f32>,@location(0) local:vec2<f32>};
@vertex fn vs(@location(0) pos:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) color:vec4<f32>,@location(3) origin:vec2<f32>,@location(4) ax:vec2<f32>,@location(5) ay:vec2<f32>,@location(6) uvo:vec2<f32>,@location(7) uvx:vec2<f32>,@location(8) uvy:vec2<f32>,@location(9) tint:vec4<f32>,@location(10) bend:vec4<f32>)->Out {
 let offset=bend.xy*sin(pos.x*3.14159265)*(1.-pos.y);
 let sway=normalize(ax+vec2(0.000001,0.))*sin(frame.padding.x*1.7+bend.w)*bend.z*(1.-pos.y);
 let p=origin+ax*pos.x+ay*pos.y+offset+sway;
 var o:Out;o.position=vec4(p/frame.size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);o.local=uvo+uvx*uv.x+uvy*uv.y;return o;}
fn hash(p:vec2<f32>)->f32{return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
fn noise(p:vec2<f32>)->f32{let i=floor(p);let f0=fract(p);let f=f0*f0*(3.-2.*f0);return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x),mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.,1.)),f.x),f.y);}
fn scene(p:vec2<f32>)->vec3<f32>{return textureSampleLevel(art,linear,clamp(p/w.viewport.xy,vec2(0.002),vec2(0.998)),0.).rgb;}
fn ripple(r:vec4<f32>,x:f32)->f32{let front=abs(x-r.x)-r.y*65.;return sin(front*0.23)*exp(-abs(front)*0.055)*exp(-r.y*1.2)*r.z;}
@fragment fn fs(i:Out)->@location(0) vec4<f32>{
 let local=i.local;let screen=i.position.xy/frame.padding.y;let time=w.time_kind.x;
 if w.time_kind.y>0.5 {
 let x=local.x;let y=local.y;let down=y-time*155.;let ribbon=noise(vec2(x*0.13+sin(y*0.017-time)*0.25,down*0.013));let threads=pow(0.5+0.5*sin(x*0.65+sin(down*0.038)+ribbon*2.),6.);let edge=min(x,w.water.y-x)+sin(y*0.055-time*3.)*1.7;let mask=smoothstep(0.,min(12.,w.water.y*0.2),edge)*smoothstep(-2.,4.,y);
 let behind=scene(screen+vec2((ribbon-0.5)*6.*w.viewport.w,0.));var water=mix(vec3(0.27,0.51,0.45),vec3(0.77,0.86,0.70),ribbon);water=mix(water,vec3(0.94,0.94,0.79),threads*0.55);let impact=1.-smoothstep(0.,30.,w.water.z-y);let foam=impact*(0.35+0.65*noise(vec2(x*0.09-time*0.9,y*0.12-time*2.)));water=mix(water,vec3(0.90,0.93,0.79),foam);return vec4(mix(behind,water,mask*(0.28+ribbon*0.18+foam*0.12)),1.);
 }
 let x=local.x+w.water.x;var wave=sin(x*0.042-time*1.8)*1.25+sin(x*0.091+time*1.1)*0.55;for(var n=0u;n<4u;n++){wave+=ripple(w.ripples[n],local.x);}let depth=local.y-wave;if depth<0.{discard;}let fade=clamp(depth/160.,0.,1.);let drift=vec2(x*0.014-time*0.20,depth*0.08+time*0.12);let n=noise(drift);let n2=noise(drift*1.8+vec2(time*0.32,4.7));let bend=vec2((n-0.5)*6.,sin(x*0.045+depth*0.09-time*2.)*1.3)*w.viewport.w;let refracted=scene(screen+bend);let reflected=scene(vec2(screen.x+bend.x*1.6,w.viewport.z-min(depth*0.55,180.)*w.viewport.w-5.+bend.y));let tint=mix(vec3(0.32,0.57,0.49),vec3(0.10,0.30,0.29),fade);var color=mix(refracted,tint,0.42+fade*0.25);color=mix(color,reflected,0.22*(1.-fade*0.7));let ribbons=sin(depth*0.34+n*4.8-time*0.9+sin(x*0.019-time*0.8));let glint=smoothstep(0.90,1.,ribbons)*smoothstep(0.32,0.72,n2);color+=vec3(0.20,0.24,0.16)*glint*(1.-fade*0.7)*0.45;let caustic=pow(max(0.,1.-abs(n+n2-1.)*7.),3.);color+=vec3(0.10,0.15,0.08)*caustic*fade*0.32;let foam=(1.-smoothstep(0.5,2.2,depth))*(0.38+0.40*noise(vec2(x*0.09-time*0.45,1.)));let bank=exp(-min(local.x,w.water.y-local.x)*0.18)*exp(-depth*0.045);color=mix(color,vec3(0.77,0.84,0.63),clamp(foam+bank*0.25,0.,0.8));return vec4(color,1.);
}
