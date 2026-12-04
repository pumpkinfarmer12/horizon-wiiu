#version 450
// Terrain: one section's mesh per draw. A vertex is 16 bytes, all normalized integers scaled back here:
//   aPos   u16 x, y, z in 1/128 block from one block below the section's corner, and the texture layer
//   aTex   u8 u, v in 1/8 texel, sky light and block light (0..15, ×17: smooth between levels)
//   aColor u8 rgb: biome tint × face shade × corner occlusion; a: which moving texture it is, 255 none
layout(location = 0) in vec4 aPos;
layout(location = 1) in vec4 aTex;
layout(location = 2) in vec4 aColor;

uniform mat4 uViewProj;
uniform vec4 uChunk;     // the section's corner in world space
uniform vec4 uEye;       // the eye
uniform vec4 uFog;       // where fog starts and ends: all round, and sideways at the view distance
uniform vec4 uSkyLight;  // sky light's colour times its strength; w: the brightness setting
uniform vec4 uAmbient;   // light that is everywhere; w: torchlight's strength
uniform vec4 uMoving[10]; // how many layers on each of the 40 moving textures is now

out vec4 vColor;
out vec3 vUV;
out float vFog;

float brightness(float level) {
    return level / (4.0 - 3.0 * level);
}

void main() {
    vec4 pos = floor(aPos * 65535.0 + 0.5);
    vec3 world = uChunk.xyz + pos.xyz * (1.0 / 128.0) - 1.0;
    // The moving texture's own number, picked out by what it is not far from: indexing uniforms by a
    // computed number doesn't work (seen in Cemu).
    vec4 off = vec4(floor(aColor.a * 255.0 + 0.5)) - vec4(0.0, 1.0, 2.0, 3.0);
    float layer = pos.w;
    layer += dot(1.0 - min(abs(off - 0.0), 1.0), uMoving[0]);
    layer += dot(1.0 - min(abs(off - 4.0), 1.0), uMoving[1]);
    layer += dot(1.0 - min(abs(off - 8.0), 1.0), uMoving[2]);
    layer += dot(1.0 - min(abs(off - 12.0), 1.0), uMoving[3]);
    layer += dot(1.0 - min(abs(off - 16.0), 1.0), uMoving[4]);
    layer += dot(1.0 - min(abs(off - 20.0), 1.0), uMoving[5]);
    layer += dot(1.0 - min(abs(off - 24.0), 1.0), uMoving[6]);
    layer += dot(1.0 - min(abs(off - 28.0), 1.0), uMoving[7]);
    layer += dot(1.0 - min(abs(off - 32.0), 1.0), uMoving[8]);
    layer += dot(1.0 - min(abs(off - 36.0), 1.0), uMoving[9]);
    vUV = vec3(floor(aTex.xy * 255.0 + 0.5) * (1.0 / 128.0), layer);
    // lightmap.fsh
    float p = 2.0 * aTex.w - 1.0;
    vec3 torch = mix(vec3(1.0, 0.847, 0.549), vec3(1.0), 0.9 * p * p) * (brightness(aTex.w) * uAmbient.w);
    vec3 light = clamp(uAmbient.rgb + uSkyLight.rgb * brightness(aTex.z) + torch, 0.0, 1.0);
    float most = max(max(light.r, light.g), max(light.b, 0.001));
    float less = 1.0 - most;
    less *= less;
    light = mix(light, light * ((1.0 - less * less) / most), uSkyLight.w);
    vColor = vec4(aColor.rgb * light, 1.0);
    vec3 away = world - uEye.xyz;
    float round = clamp((length(away) - uFog.x) / (uFog.y - uFog.x), 0.0, 1.0);
    float side = clamp((max(length(away.xz), abs(away.y)) - uFog.z) / (uFog.w - uFog.z), 0.0, 1.0);
    vFog = max(round, side);
    gl_Position = uViewProj * vec4(world, 1.0);
}
