// Private D3D11 bridge for VapourSynth RGB48. No disk I/O per frame.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d11.h>
#include <wrl/client.h>
#include <cstdint>
#include <cstring>
#include <memory>
#include "easu_bytecode.h"
#include "rcas_bytecode.h"

using Microsoft::WRL::ComPtr;
struct Plane {
    ComPtr<ID3D11Texture2D> texture;
    ComPtr<ID3D11ShaderResourceView> srv;
    ComPtr<ID3D11UnorderedAccessView> uav;
};
struct Scaler {
    UINT sw, sh, dw, dh;
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11ComputeShader> easu, rcas;
    ComPtr<ID3D11SamplerState> sampler;
    ComPtr<ID3D11Buffer> constants;
    Plane input[3], middle[3], output[3];
    ComPtr<ID3D11Texture2D> staging[3];

    bool plane(Plane& p, UINT w, UINT h, bool writable) {
        D3D11_TEXTURE2D_DESC d{};
        d.Width=w; d.Height=h; d.MipLevels=1; d.ArraySize=1;
        d.Format=DXGI_FORMAT_R16_UNORM; d.SampleDesc.Count=1;
        d.BindFlags=D3D11_BIND_SHADER_RESOURCE | (writable ? D3D11_BIND_UNORDERED_ACCESS : 0);
        return SUCCEEDED(device->CreateTexture2D(&d,nullptr,&p.texture))
            && SUCCEEDED(device->CreateShaderResourceView(p.texture.Get(),nullptr,&p.srv))
            && (!writable || SUCCEEDED(device->CreateUnorderedAccessView(p.texture.Get(),nullptr,&p.uav)));
    }
    bool init(float sharpness) {
        if (FAILED(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,0,nullptr,0,
                 D3D11_SDK_VERSION,&device,nullptr,&context))) return false;
        if (FAILED(device->CreateComputeShader(easu_bytecode,sizeof(easu_bytecode),nullptr,&easu))
            || FAILED(device->CreateComputeShader(rcas_bytecode,sizeof(rcas_bytecode),nullptr,&rcas))) return false;
        D3D11_SAMPLER_DESC sd{};
        sd.Filter=D3D11_FILTER_MIN_MAG_MIP_POINT;
        sd.AddressU=sd.AddressV=sd.AddressW=D3D11_TEXTURE_ADDRESS_CLAMP;
        sd.ComparisonFunc=D3D11_COMPARISON_NEVER; sd.MaxLOD=D3D11_FLOAT32_MAX;
        if (FAILED(device->CreateSamplerState(&sd,&sampler))) return false;
        float params[8]={float(sw),float(sh),float(dw),float(dh),sharpness,0,0,0};
        D3D11_BUFFER_DESC bd{}; bd.ByteWidth=sizeof(params); bd.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
        D3D11_SUBRESOURCE_DATA data{}; data.pSysMem=params;
        if (FAILED(device->CreateBuffer(&bd,&data,&constants))) return false;
        for (int i=0;i<3;++i) {
            if (!plane(input[i],sw,sh,false) || !plane(middle[i],dw,dh,true) || !plane(output[i],dw,dh,true)) return false;
            D3D11_TEXTURE2D_DESC d{}; output[i].texture->GetDesc(&d);
            d.BindFlags=0; d.Usage=D3D11_USAGE_STAGING; d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
            if (FAILED(device->CreateTexture2D(&d,nullptr,&staging[i]))) return false;
        }
        return true;
    }
    void pass(ID3D11ComputeShader* shader, Plane* in, Plane* out) {
        ID3D11ShaderResourceView* sr[3]={in[0].srv.Get(),in[1].srv.Get(),in[2].srv.Get()};
        ID3D11UnorderedAccessView* ua[3]={out[0].uav.Get(),out[1].uav.Get(),out[2].uav.Get()};
        context->CSSetShader(shader,nullptr,0);
        context->CSSetShaderResources(0,3,sr);
        context->CSSetUnorderedAccessViews(0,3,ua,nullptr);
        context->Dispatch((dw+7)/8,(dh+7)/8,1);
        ID3D11ShaderResourceView* emptySr[3]={};
        ID3D11UnorderedAccessView* emptyUa[3]={};
        context->CSSetShaderResources(0,3,emptySr);
        context->CSSetUnorderedAccessViews(0,3,emptyUa,nullptr);
    }
    bool run(const void* const* src, const UINT* srcStride, void* const* dst, const UINT* dstStride) {
        for(int i=0;i<3;++i) {
            if (!src[i] || !dst[i] || srcStride[i]<sw*2 || dstStride[i]<dw*2) return false;
            context->UpdateSubresource(input[i].texture.Get(),0,nullptr,src[i],srcStride[i],0);
        }
        ID3D11Buffer* cb=constants.Get(); ID3D11SamplerState* ss=sampler.Get();
        context->CSSetConstantBuffers(0,1,&cb); context->CSSetSamplers(0,1,&ss);
        pass(easu.Get(),input,middle);
        pass(rcas.Get(),middle,output);
        for(int i=0;i<3;++i) context->CopyResource(staging[i].Get(),output[i].texture.Get());
        for(int i=0;i<3;++i) {
            D3D11_MAPPED_SUBRESOURCE m{};
            if (FAILED(context->Map(staging[i].Get(),0,D3D11_MAP_READ,0,&m))) return false;
            for(UINT y=0;y<dh;++y)
                std::memcpy(static_cast<char*>(dst[i])+size_t(y)*dstStride[i],
                            static_cast<const char*>(m.pData)+size_t(y)*m.RowPitch,size_t(dw)*2);
            context->Unmap(staging[i].Get(),0);
        }
        return true;
    }
};
extern "C" __declspec(dllexport) Scaler* fsr_create(UINT sw,UINT sh,UINT dw,UINT dh,float sharpness) noexcept {
    if (!sw || !sh || dw<sw || dh<sh || dw>8192 || dh>8192 || !(sharpness>=0 && sharpness<=2)) return nullptr;
    try {
        auto s=std::make_unique<Scaler>();
        s->sw=sw; s->sh=sh; s->dw=dw; s->dh=dh;
        return s->init(sharpness) ? s.release() : nullptr;
    } catch (...) { return nullptr; }
}
extern "C" __declspec(dllexport) int fsr_run(Scaler* s,const void* const* src,const UINT* srcStride,
                                            void* const* dst,const UINT* dstStride) noexcept {
    return s && s->run(src,srcStride,dst,dstStride);
}
extern "C" __declspec(dllexport) void fsr_destroy(Scaler* s) noexcept { delete s; }
