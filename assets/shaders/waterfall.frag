#version 100
precision highp float;
varying highp vec2 local;
varying highp vec2 screen;
uniform sampler2D _ScreenTexture;
uniform float Time;
uniform vec4 Water;
uniform vec4 Viewport;
float hash(vec2 p) { return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
float noise(vec2 p) {
    vec2 i=floor(p), f=fract(p); f=f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);
}
void main() {
    float x=local.x, y=local.y;
    float down=y-Time*155.0;
    float ribbon=noise(vec2(x*0.13+sin(y*0.017-Time)*0.25,down*0.013));
    float threads=pow(0.5+0.5*sin(x*0.65+sin(down*0.038)+ribbon*2.0),6.0);
    float edge=min(x,Water.y-x)+sin(y*0.055-Time*3.0)*1.7;
    float mask=smoothstep(0.0,min(12.0,Water.y*0.2),edge)*smoothstep(-2.0,4.0,y);
    vec2 uv=vec2((screen.x+(ribbon-0.5)*6.0*Viewport.w)/Viewport.x,1.0-screen.y/Viewport.y);
    vec3 behind=texture2D(_ScreenTexture,clamp(uv,vec2(0.002),vec2(0.998))).rgb;
    vec3 water=mix(vec3(0.27,0.51,0.45),vec3(0.77,0.86,0.70),ribbon);
    water=mix(water,vec3(0.94,0.94,0.79),threads*0.55);
    float impact=1.0-smoothstep(0.0,30.0,Water.z-y);
    float foam=impact*(0.35+0.65*noise(vec2(x*0.09-Time*0.9,y*0.12-Time*2.0)));
    water=mix(water,vec3(0.90,0.93,0.79),foam);
    // Composite explicitly with the captured scene, matching the pool shader.
    gl_FragColor=vec4(mix(behind,water,mask*(0.28+ribbon*0.18+foam*0.12)),1.0);
}
