#version 450
// Lines and flat shapes: the block outline (world space, through uViewProj) and the HUD (clip
// space, with an identity matrix). A vertex is a float position and an RGBA colour.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec4 aColor;

uniform mat4 uViewProj;

out vec4 vColor;

void main() {
    vColor = aColor;
    gl_Position = uViewProj * vec4(aPos, 1.0);
}
