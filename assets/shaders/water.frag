#version 100
precision highp float;
varying highp vec2 local;
varying highp vec2 screen;
uniform sampler2D _ScreenTexture;
uniform float Time;
// world X (wrapped), width, depth, unused
uniform vec4 Water;
// viewport width/height, surface screen Y, zoom
uniform vec4 Viewport;
// ripple X relative to pool, age, strength, unused
uniform vec4 Ripple0;
uniform vec4 Ripple1;
uniform vec4 Ripple2;
uniform vec4 Ripple3;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
float ripple(vec4 r) {
    float age = r.y;
    float distance = abs(local.x-r.x);
    float front = distance-age*65.0;
    return sin(front*0.23)*exp(-abs(front)*0.055)*exp(-age*1.2)*r.z;
}
vec3 scene(vec2 p) {
    vec2 uv = vec2(p.x/Viewport.x, 1.0-p.y/Viewport.y);
    return texture2D(_ScreenTexture, clamp(uv,vec2(0.002),vec2(0.998))).rgb;
}
void main() {
    float x = local.x + Water.x;
    float wave = sin(x*0.042-Time*1.8)*1.25 + sin(x*0.091+Time*1.1)*0.55;
    wave += ripple(Ripple0)+ripple(Ripple1)+ripple(Ripple2)+ripple(Ripple3);
    float depth = local.y-wave;
    if (depth < 0.0) discard;
    float fade = clamp(depth/160.0,0.0,1.0);
    vec2 drift = vec2(x*0.014-Time*0.20,depth*0.08+Time*0.12);
    float n = noise(drift);
    float n2 = noise(drift*1.8+vec2(Time*0.32,4.7));
    vec2 bend = vec2((n-0.5)*6.0,sin(x*0.045+depth*0.09-Time*2.0)*1.3)*Viewport.w;
    vec3 refracted = scene(screen+bend);
    vec3 reflected = scene(vec2(screen.x+bend.x*1.6,Viewport.z-min(depth*0.55,180.0)*Viewport.w-5.0+bend.y));
    vec3 tint = mix(vec3(0.32,0.57,0.49),vec3(0.10,0.30,0.29),fade);
    vec3 color = mix(refracted,tint,0.42+fade*0.25);
    color = mix(color,reflected,0.22*(1.0-fade*0.7));
    // Narrow drifting ribbons of light, stretched along the stream.
    float ribbons = sin(depth*0.34+n*4.8-Time*0.9+sin(x*0.019-Time*0.8));
    float glint = smoothstep(0.90,1.0,ribbons)*smoothstep(0.32,0.72,n2);
    color += vec3(0.20,0.24,0.16)*glint*(1.0-fade*0.7)*0.45;
    float caustic = pow(max(0.0,1.0-abs(n+n2-1.0)*7.0),3.0);
    color += vec3(0.10,0.15,0.08)*caustic*fade*0.32;
    // A broken cream-green meniscus and softly lit shallows at the banks.
    float foam = (1.0-smoothstep(0.5,2.2,depth))*(0.38+0.40*noise(vec2(x*0.09-Time*0.45,1.0)));
    float bank = exp(-min(local.x,Water.y-local.x)*0.18)*exp(-depth*0.045);
    color = mix(color,vec3(0.77,0.84,0.63),clamp(foam+bank*0.25,0.0,0.8));
    gl_FragColor = vec4(color,1.0);
}
