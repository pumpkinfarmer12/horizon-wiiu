#version 450
in vec4 vColor;
in vec2 vUV;
layout(binding = 0) uniform sampler2D uImage;
out vec4 FragColor;
void main() {
    FragColor = texture(uImage, vUV) * vColor;
}
