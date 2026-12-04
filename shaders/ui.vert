#version 450
// The interface: textured quads in clip space. aPos is x, y and the place in the interface image.
layout(location = 0) in vec4 aPos;
layout(location = 1) in vec4 aColor;
out vec4 vColor;
out vec2 vUV;
void main() {
    vColor = aColor;
    vUV = aPos.zw;
    gl_Position = vec4(aPos.xy, 0.0, 1.0);
}
