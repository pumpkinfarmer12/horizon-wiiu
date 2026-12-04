#version 450
in vec4 vColor;
in vec3 vUV;
in float vFog;
uniform vec4 uFogColor;
uniform vec4 uCutout;
uniform vec4 uTint;
layout(binding = 0) uniform sampler2DArray uImage;
out vec4 FragColor;
void main() {
    vec4 c = texture(uImage, vUV) * vColor * uTint;
    if (c.a < uCutout.x) {
        discard;
    }
    FragColor = vec4(mix(c.rgb, uFogColor.rgb, vFog), c.a);
}
