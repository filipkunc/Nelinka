// Polar depth map + deterministic tent PCF. Compare depths before interpolating
// neighboring texels: linear filtering packed depths would leak at silhouettes.
struct Frame { size:vec2<f32>, padding:vec2<f32> };
@group(0) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(0) var shadow_map:texture_2d<f32>;
@group(1) @binding(1) var linear:sampler;
struct Out {
 @builtin(position) position:vec4<f32>,
 @location(0) uv:vec2<f32>,
 @location(1) color:vec4<f32>,
 @location(2) parameters:vec2<f32>,
};
@vertex fn vs(@location(0) pos:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) color:vec4<f32>,@location(3) origin:vec2<f32>,@location(4) ax:vec2<f32>,@location(5) ay:vec2<f32>,@location(6) uvo:vec2<f32>,@location(7) uvx:vec2<f32>,@location(8) uvy:vec2<f32>,@location(9) tint:vec4<f32>,@location(10) bend:vec4<f32>)->Out {
 let p=origin+ax*pos.x+ay*pos.y;
 var o:Out;
 o.position=vec4(p/frame.size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
 o.uv=uvo+uvx*uv.x+uvy*uv.y;o.color=color*tint;o.parameters=bend.xy;
 return o;
}
fn depths(index:i32, size:i32, range:f32, row:i32)->vec2<f32> {
 let wrapped=((index%size)+size)%size;
 let packed=textureLoad(shadow_map,vec2<i32>(wrapped,row),0);
 return vec2(dot(packed.rg,vec2(65280.,255.)),dot(packed.ba,vec2(65280.,255.)))/65535.*range;
}
fn compare(index:i32,size:i32,range:f32,distance:f32,bias:f32)->f32 {
 let pair=depths(index,size,range,0);
 // Entry/exit of the nearest caster preserves lit receivers, while a nearer
 // caster still blocks the light. A subpixel bias suppresses contact aliasing.
 if distance<=pair.x+bias { return 1.; }
 return 1.-smoothstep(pair.y+bias,pair.y+bias+1.,distance);
}
@fragment fn fs(i:Out)->@location(0) vec4<f32> {
 let radius=i.parameters.x;
 let delta=(i.uv*2.-1.)*radius;
 let distance=length(delta);
 let pixel=max(length(fwidth(delta)),0.5);
 let size=i32(textureDimensions(shadow_map).x);
 let range=radius+1.;
 var visibility=1.;
 if distance>0.01 && distance<radius {
  let coordinate=fract(atan2(delta.y,delta.x)/6.283185307+1.)*f32(size);
  let width=max(i.parameters.y/radius*f32(size)/6.283185307,1.);
  let bias=max(0.75,pixel*0.5);
  let bounds=depths(i32(floor(coordinate)),size,range,1);
  // Bounds cover all PCF taps, including their interpolated neighbor. Decode
  // identically to row zero so these branches preserve the full filter result.
  if distance<=bounds.x+bias {
   visibility=1.;
  } else if distance>=bounds.y+bias+1. {
   visibility=0.;
  } else {
  var total=0.; var light=0.;
  for(var tap=-16;tap<=16;tap=tap+1) {
   let weight=f32(17-abs(tap));
   let x=coordinate+f32(tap)/16.*width;
   let base=i32(floor(x));
   let a=compare(base,size,range,distance,bias);
   let b=compare(base+1,size,range,distance,bias);
   light+=weight*mix(a,b,fract(x));total+=weight;
  }
  visibility=light/total;
  }
 }
 let falloff=pow(max(1.-distance*distance/(radius*radius),0.),2.);
 return vec4(i.color.rgb,i.color.a*visibility*falloff);
}
