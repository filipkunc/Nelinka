// A small fixed tent blur of the combined silhouette mask, plus radial glow.
struct Frame { size:vec2<f32>, padding:vec2<f32> };
@group(0) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(0) var shadow_mask:texture_2d<f32>;
@group(1) @binding(1) var linear:sampler;
struct Out {
 @builtin(position) position:vec4<f32>,
 @location(0) uv:vec2<f32>,
 @location(1) color:vec4<f32>,
};
@vertex fn vs(@location(0) pos:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) color:vec4<f32>,@location(3) origin:vec2<f32>,@location(4) ax:vec2<f32>,@location(5) ay:vec2<f32>,@location(6) uvo:vec2<f32>,@location(7) uvx:vec2<f32>,@location(8) uvy:vec2<f32>,@location(9) tint:vec4<f32>,@location(10) bend:vec4<f32>)->Out {
 let p=origin+ax*pos.x+ay*pos.y;
 var o:Out;
 o.position=vec4(p/frame.size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
 o.uv=uvo+uvx*uv.x+uvy*uv.y;o.color=color*tint;
 return o;
}
@fragment fn fs(i:Out)->@location(0) vec4<f32> {
 let texel=1./vec2<f32>(textureDimensions(shadow_mask));
 var shadow=0.;
 for(var y=-1;y<=1;y=y+1) {
  for(var x=-1;x<=1;x=x+1) {
   let weight=f32((2-abs(x))*(2-abs(y)));
   shadow+=weight*textureSample(shadow_mask,linear,i.uv+vec2<f32>(f32(x),f32(y))*texel*4.).r;
  }
 }
 let delta=i.uv*2.-1.;
 let falloff=pow(max(1.-dot(delta,delta),0.),2.);
 return vec4(i.color.rgb,i.color.a*(1.-shadow/16.)*falloff);
}
