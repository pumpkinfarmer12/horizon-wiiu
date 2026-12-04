#version 450
in vec4 vColor;
in vec3 vUV;
in float vFog;
uniform vec4 uFogColor;
uniform vec4 uCutout;
uniform vec4 uTint;
layout(binding = 0) uniform sampler2D uImage;
out vec4 FragColor;
void main() {
    // uCutout.y: only the picture's shape counts, not its colours.
    vec4 t = texture(uImage, vUV.xy);
    vec4 c = vec4(mix(t.rgb, vec3(1.0), uCutout.y), t.a) * vColor * uTint;
    if (c.a < uCutout.x) {
        discard;
    }
    FragColor = vec4(mix(c.rgb, uFogColor.rgb, vFog), c.a);
}
