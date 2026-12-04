#version 450
// Everything that isn't terrain or interface: positions in world (or hand) space, worked out by the CPU.
layout(location = 0) in vec4 aPos;    // x, y, z; w is 1
layout(location = 1) in vec4 aUV;     // place in the image and its layer, as fractions of 65535
layout(location = 2) in vec4 aColor;
uniform mat4 uViewProj;
uniform vec4 uEye;    // the eye, and how much fog there is (0 none)
uniform vec4 uFog;    // where fog starts and ends: all round, and sideways at the view distance
uniform vec4 uSize;   // turns aUV.xy into 0..1 across the image
out vec4 vColor;
out vec3 vUV;
out float vFog;
void main() {
    vColor = aColor;
    vUV = vec3(aUV.xy * uSize.xy, floor(aUV.z * 65535.0 + 0.5));
    vec3 away = aPos.xyz - uEye.xyz;
    float round = clamp((length(away) - uFog.x) / (uFog.y - uFog.x), 0.0, 1.0);
    float side = clamp((max(length(away.xz), abs(away.y)) - uFog.z) / (uFog.w - uFog.z), 0.0, 1.0);
    vFog = max(round, side) * uEye.w;
    gl_Position = uViewProj * vec4(aPos.xyz, 1.0);
}
