// Included once by the patched RIFE translation unit.
#include "otter_fsr_shaders.h"

int RIFE::init_fsr()
{
    if (!fsr_width) return 0;
    std::vector<uint32_t> spirv;
    std::vector<ncnn::vk_specialization_type> specializations;
    // The NCNN reflector relies on named SPIR-V members (ERR-34).
    // Never submit a pipeline layout that disagrees with the shader.
    const auto compile_checked = [&](const char* shader) {
        spirv.clear();
        if (ncnn::compile_spirv_module(shader, flownet.opt, spirv) != 0 || spirv.size() < 5)
            return false;
        ncnn::ShaderInfo info{};
        return ncnn::resolve_shader_info(spirv.data(),spirv.size()*sizeof(uint32_t),info) == 0
            && info.push_constant_count == 7 && info.binding_count == 2
            && info.binding_types[0] == 1 && info.binding_types[1] == 1
            && info.specialization_count == 0;
    };
    if (!compile_checked(otter_easu)) return -1;
    fsr_easu = new ncnn::Pipeline(vkdev);
    fsr_easu->set_optimal_local_size_xyz(8,8,1);
    if (fsr_easu->create(spirv.data(),spirv.size()*sizeof(uint32_t),specializations) != 0) return -1;
    if (!compile_checked(otter_rcas)) return -1;
    fsr_rcas = new ncnn::Pipeline(vkdev);
    fsr_rcas->set_optimal_local_size_xyz(8,8,1);
    return fsr_rcas->create(spirv.data(),spirv.size()*sizeof(uint32_t),specializations);
}

void RIFE::record_fsr(ncnn::VkCompute& cmd, const ncnn::VkMat& padded,
                      int valid_w, int valid_h, ncnn::VkMat& result, const ncnn::Option& opt) const
{
    // EASU's coordinate system is the unpadded inference image. The actual
    // row pitch is padded.w, while each plane begins at padded.cstep.
    // A separate push constant for row pitch avoids sampling alignment padding.
    ncnn::VkMat intermediate;
    if (padded.empty() || padded.w < valid_w || padded.h < valid_h || padded.c != 3 || padded.elempack != 1)
        return;
    intermediate.create(fsr_width,fsr_height,3,sizeof(float),1,opt.blob_vkallocator);
    result.create(fsr_width,fsr_height,3,sizeof(float),1,opt.blob_vkallocator);
    if (intermediate.empty() || result.empty()) {
        result.release();
        return;
    }
    const auto dispatch = [&](ncnn::Pipeline* pipeline, const ncnn::VkMat& in,
                              const ncnn::VkMat& out, int w, int h) {
        std::vector<ncnn::VkMat> bindings{in,out};
        std::vector<ncnn::vk_constant_type> constants(7);
        constants[0].i=w; constants[1].i=h; constants[2].i=static_cast<int>(in.cstep);
        constants[3].i=out.w; constants[4].i=out.h; constants[5].i=static_cast<int>(out.cstep);
        constants[6].i=in.w;
        ncnn::VkMat grid;
        grid.dims=3; grid.w=out.w; grid.h=out.h; grid.c=1;
        cmd.record_pipeline(pipeline,bindings,constants,grid);
    };
    dispatch(fsr_easu,padded,intermediate,valid_w,valid_h);
    dispatch(fsr_rcas,intermediate,result,fsr_width,fsr_height);
}
