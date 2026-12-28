// AMD FSR 1.0 FP32, SDR RGB in [0,1]. Vendored MIT headers are unmodified.
#define A_GPU 1
#define A_HLSL 1
#include "ffx_a.h"
cbuffer Params : register(b0) {
    float2 sourceSize;
    float2 targetSize;
    float sharpness;
    float3 padding;
};
Texture2D<float> r : register(t0);
Texture2D<float> g : register(t1);
Texture2D<float> b : register(t2);
SamplerState clampSampler : register(s0);
RWTexture2D<float> outR : register(u0);
RWTexture2D<float> outG : register(u1);
RWTexture2D<float> outB : register(u2);
#ifdef EASU
#define FSR_EASU_F 1
#include "ffx_fsr1.h"
AF4 FsrEasuRF(AF2 p) { return r.GatherRed(clampSampler, p); }
AF4 FsrEasuGF(AF2 p) { return g.GatherRed(clampSampler, p); }
AF4 FsrEasuBF(AF2 p) { return b.GatherRed(clampSampler, p); }
#else
#define FSR_RCAS_F 1
#define FSR_RCAS_DENOISE 1
#include "ffx_fsr1.h"
AF4 FsrRcasLoadF(ASU2 p) {
    p = clamp(p, int2(0,0), int2(targetSize)-1);
    return float4(r.Load(int3(p,0)), g.Load(int3(p,0)), b.Load(int3(p,0)), 1);
}
void FsrRcasInputF(inout AF1 r, inout AF1 g, inout AF1 b) {}
#endif
[numthreads(8,8,1)]
void main(uint3 tid : SV_DispatchThreadID) {
    if (any(tid.xy >= uint2(targetSize))) return;
    float3 rgb;
#ifdef EASU
    uint4 c0,c1,c2,c3;
    FsrEasuCon(c0,c1,c2,c3,sourceSize.x,sourceSize.y,sourceSize.x,sourceSize.y,targetSize.x,targetSize.y);
    FsrEasuF(rgb,tid.xy,c0,c1,c2,c3);
#else
    uint4 c;
    FsrRcasCon(c,sharpness);
    FsrRcasF(rgb.r,rgb.g,rgb.b,tid.xy,c);
#endif
    rgb = saturate(rgb);
    outR[tid.xy] = rgb.r;
    outG[tid.xy] = rgb.g;
    outB[tid.xy] = rgb.b;
}
