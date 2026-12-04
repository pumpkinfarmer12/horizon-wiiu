#version 450
in vec4 vColor;
in vec3 vUV;
in float vFog;

uniform vec4 uFogColor;
uniform vec4 uCutout;  // x: texels with less alpha are dropped (0.5 opaque pass, ~0 blended pass)
layout(binding = 0) uniform sampler2DArray uBlocks;

out vec4 FragColor;

void main() {
    vec4 texel = texture(uBlocks, vUV);
    if (texel.a < uCutout.x) {
        discard;
    }
    FragColor = vec4(mix(texel.rgb * vColor.rgb, uFogColor.rgb, vFog), texel.a);
}
