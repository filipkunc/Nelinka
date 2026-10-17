struct Frame {size:vec2<f32>,padding:vec2<f32>};
@group(0) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(0) var art:texture_2d<f32>;
@group(1) @binding(1) var linear:sampler;
struct Out {@builtin(position) position:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) color:vec4<f32>};
@vertex fn vs(@location(0) pos:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) color:vec4<f32>,@location(3) origin:vec2<f32>,@location(4) ax:vec2<f32>,@location(5) ay:vec2<f32>,@location(6) uvo:vec2<f32>,@location(7) uvx:vec2<f32>,@location(8) uvy:vec2<f32>,@location(9) tint:vec4<f32>,@location(10) bend:vec4<f32>)->Out {
 let offset=bend.xy*sin(pos.x*3.14159265)*(1.-pos.y);
 let sway=normalize(ax+vec2(0.000001,0.))*sin(frame.padding.x*1.7+bend.w)*bend.z*(1.-pos.y);
 let p=origin+ax*pos.x+ay*pos.y+offset+sway;
 var o:Out;o.position=vec4(p/frame.size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);o.uv=uvo+uvx*uv.x+uvy*uv.y;o.color=color*tint;return o;}
@fragment fn fs(i:Out)->@location(0) vec4<f32>{return textureSample(art,linear,i.uv)*i.color;}
