#version 100
attribute vec3 position;
attribute vec2 texcoord;
uniform mat4 Model;
uniform mat4 Projection;
varying highp vec2 local;
varying highp vec2 screen;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    local = texcoord;
    screen = position.xy;
}
