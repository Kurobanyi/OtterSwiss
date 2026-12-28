"""Apply the OtterSwiss Vulkan FSR extension to the exact upstream RIFE revision.

Only a disposable checkout under target/ or the CI work directory is modified.
The vendored AMD headers are unchanged; shaders are embedded as UTF-8 arrays.
"""
import hashlib
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FSR = ROOT / "src/core/player/fsr1"
UPSTREAM = {
    "rife.h": "5c661f7cbdd2de0b23aa2bf9ba47805cd34ad5a7",
    "rife.cpp": "c5a259be7642ffc73f1b76342e4e2314a3e48ace",
    "plugin.cpp": "337fb29dc65104f71ad0cd37938694e5e23bbb70",
}

def replace(text, before, after):
    if text.count(before) != 1:
        raise ValueError(f"Upstream anchor mismatch: {before[:100]}")
    return text.replace(before, after, 1)

def prepare(directory):
    path = directory / "RIFE"
    files = {}
    for name, expected in UPSTREAM.items():
        data = (path / name).read_bytes().replace(b"\r\n", b"\n")
        actual = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        if actual != expected:
            raise ValueError(f"Unexpected upstream blob {name}: {actual}")
        files[name] = data.decode("utf-8")

    header = files["rife.h"]
    header = replace(header, "int padding = 32);", "int padding = 32, int fsr_width = 0, int fsr_height = 0);")
    header = header.replace("const float timestep) const;", "const float timestep, ptrdiff_t dst_stride = 0) const;")
    header = replace(header, "    ncnn::VulkanDevice* vkdev;", """    int fsr_width, fsr_height;
    ncnn::Pipeline* fsr_easu = nullptr;
    ncnn::Pipeline* fsr_rcas = nullptr;
    int init_fsr();
    void record_fsr(ncnn::VkCompute&, const ncnn::VkMat&, int, int, ncnn::VkMat&, const ncnn::Option&) const;
    ncnn::VulkanDevice* vkdev;""")

    cpp = files["rife.cpp"]
    cpp = replace(cpp, "int _padding)\n{", "int _padding, int _fsr_width, int _fsr_height)\n{\n    fsr_width = _fsr_width;\n    fsr_height = _fsr_height;")
    cpp = replace(cpp, "    // cleanup preprocess and postprocess pipeline", "    delete fsr_easu;\n    delete fsr_rcas;\n    // cleanup preprocess and postprocess pipeline")
    cpp = replace(cpp, "    return 0;\n}\n\nint RIFE::process(", "    return init_fsr();\n}\n\nint RIFE::process(")
    cpp = cpp.replace("const float timestep) const\n{", "const float timestep, ptrdiff_t dst_stride) const\n{")
    cpp = replace(cpp, "dstR, dstG, dstB, w, h, stride, timestep);", "dstR, dstG, dstB, w, h, stride, timestep, dst_stride);")
    start = cpp.index("int RIFE::process_v4(")
    prefix, v4 = cpp[:start], cpp[start:]
    # Only this v4 route changes. RIFE's padded network output is still GPU
    # resident; bypass its denormalizing postprocess when FSR is active.
    v4 = replace(v4, "        out_gpu.create(w, h, channels, sizeof(float), 1, blob_vkallocator);", """        if (fsr_width) {
            record_fsr(cmd, out_gpu_padded, w, h, out_gpu, opt);
        } else {
        out_gpu.create(w, h, channels, sizeof(float), 1, blob_vkallocator);""")
    v4 = replace(v4, "    }\n\n    // download", "        }\n    }\n\n    // download")
    v4 = replace(v4, "        cmd.submit_and_wait();", """        if (cmd.submit_and_wait() != 0 || out.empty()) {
            vkdev->reclaim_blob_allocator(blob_vkallocator);
            vkdev->reclaim_staging_allocator(staging_vkallocator);
            return -1;
        }""")
    v4 = replace(v4, "        cmd.record_clone(out_gpu, out, opt);",
                 "        if (!out_gpu.empty()) cmd.record_clone(out_gpu, out, opt);")
    v4 = replace(v4, """        for (auto y{ 0 }; y < h; y++) {
            for (auto x{ 0 }; x < w; x++) {
                dstR[stride * y + x] = outR[w * y + x] * (1 / 255.0f);
                dstG[stride * y + x] = outG[w * y + x] * (1 / 255.0f);
                dstB[stride * y + x] = outB[w * y + x] * (1 / 255.0f);""", """        const int dw = fsr_width ? fsr_width : w;
        const int dh = fsr_height ? fsr_height : h;
        const ptrdiff_t ds = dst_stride ? dst_stride : stride;
        const float scale = fsr_width ? 1.0f : (1 / 255.0f);
        for (int y = 0; y < dh; ++y) {
            for (int x = 0; x < dw; ++x) {
                dstR[ds * y + x] = outR[dw * y + x] * scale;
                dstG[ds * y + x] = outG[dw * y + x] * scale;
                dstB[ds * y + x] = outB[dw * y + x] * scale;""")
    cpp = prefix + v4 + '\n#include "otter_fsr.inc"\n'

    plugin = files["plugin.cpp"]
    plugin = replace(plugin, "#include <atomic>", "#include <algorithm>\n#include <cmath>\n#include <atomic>")
    plugin = replace(plugin, "    VSVideoInfo vi;", "    VSVideoInfo vi;\n    int fsr_width = 0;\n    int fsr_height = 0;")
    plugin = replace(plugin, "static void filter(", "static bool filter(")
    plugin = replace(plugin, """    d->rife->process(src0R, src0G, src0B, src1R, src1G, src1B, dstR, dstG, dstB, width, height, stride, timestep);
    d->semaphore->release();""", """    const auto dst_stride = vsapi->getStride(dst, 0) / d->vi.format.bytesPerSample;
    const int status = d->rife->process(src0R, src0G, src0B, src1R, src1G, src1B, dstR, dstG, dstB, width, height, stride, timestep, dst_stride);
    d->semaphore->release();
    return status == 0;""")
    # Scene cuts, exact source slots and trailing repeated frames must have
    # the advertised output dimensions, without running FSR or optical flow.
    plugin = replace(plugin, "static const VSFrame* VS_CC rifeGetFrame", """static VSFrame* duplicateFrame(const VSFrame* src, const RIFEData* d, VSCore* core, const VSAPI* api) {
    if (!d->fsr_width) return api->copyFrame(src,core);
    VSFrame* dst = api->newVideoFrame(&d->vi.format,d->vi.width,d->vi.height,src,core);
    const int sw=api->getFrameWidth(src,0), sh=api->getFrameHeight(src,0);
    for (int p=0;p<3;++p) {
        const auto* in=reinterpret_cast<const float*>(api->getReadPtr(src,p));
        auto* out=reinterpret_cast<float*>(api->getWritePtr(dst,p));
        const auto ss=api->getStride(src,p)/sizeof(float), ds=api->getStride(dst,p)/sizeof(float);
        for (int y=0;y<d->vi.height;++y) {
            const float fy=std::clamp((y+0.5f)*sh/d->vi.height-0.5f,0.0f,float(sh-1));
            const int y0=int(fy), y1=std::min(y0+1,sh-1);
            for (int x=0;x<d->vi.width;++x) {
                const float fx=std::clamp((x+0.5f)*sw/d->vi.width-0.5f,0.0f,float(sw-1));
                const int x0=int(fx), x1=std::min(x0+1,sw-1);
                const float a=in[y0*ss+x0]+(in[y0*ss+x1]-in[y0*ss+x0])*(fx-x0);
                const float b=in[y1*ss+x0]+(in[y1*ss+x1]-in[y1*ss+x0])*(fx-x0);
                out[y*ds+x]=a+(b-a)*(fy-y0);
            }
        }
    }
    return dst;
}

static const VSFrame* VS_CC rifeGetFrame""")
    plugin = plugin.replace("dst = vsapi->copyFrame(src0, core);", "dst = duplicateFrame(src0, d, core, vsapi);")
    plugin = replace(plugin, "                filter(src0, src1, dst, static_cast<float>(remainder) / d->factorNum, d, vsapi);", """                if (!filter(src0, src1, dst, static_cast<float>(remainder) / d->factorNum, d, vsapi)) {
                    vsapi->freeFrame(dst);
                    vsapi->freeFrame(src0);
                    vsapi->freeFrame(src1);
                    vsapi->freeFrame(psnr);
                    vsapi->setFilterError("Otter RIFE: Vulkan processing failed", frameCtx);
                    return nullptr;
                }""")
    plugin = replace(plugin, "        d->semaphore = std::make_unique<std::counting_semaphore<>>(gpuThread);", """        d->fsr_width = vsapi->mapGetIntSaturated(in,"fsr_width",0,&err);
        if (err) d->fsr_width = 0;
        d->fsr_height = vsapi->mapGetIntSaturated(in,"fsr_height",0,&err);
        if (err) d->fsr_height = 0;
        if (d->fsr_width || d->fsr_height) {
            if (!rife_v4 || d->skip || d->fsr_width < d->vi.width || d->fsr_height < d->vi.height ||
                d->fsr_width > 8192 || d->fsr_height > 8192)
                throw "invalid FSR dimensions or unsupported model/skip combination";
        }
        d->semaphore = std::make_unique<std::counting_semaphore<>>(gpuThread);""")
    plugin = replace(plugin, "rife_v2, rife_v4, padding);", "rife_v2, rife_v4, padding, d->fsr_width, d->fsr_height);")
    plugin = replace(plugin, "        d->rife->load(wbuffer.data());", '        if (d->rife->load(wbuffer.data()) != 0) throw "FSR Vulkan pipeline creation failed";')
    plugin = replace(plugin, "        d->rife->load(modelPath);", '        if (d->rife->load(modelPath) != 0) throw "FSR Vulkan pipeline creation failed";')
    plugin = replace(plugin, "    } catch (const char* error) {", """        if (d->fsr_width) {
            d->vi.width = d->fsr_width;
            d->vi.height = d->fsr_height;
        }
    } catch (const char* error) {
        d->rife.reset();""")
    plugin = replace(plugin, '"com.holywu.rife", "rife",', '"com.otterswiss.rife.fsr", "otterrife",')
    plugin = replace(plugin, '                             "list_gpu:int:opt;",', '                             "fsr_width:int:opt;"\n                             "fsr_height:int:opt;"\n                             "list_gpu:int:opt;",')

    shader = (FSR / "vulkan.comp").read_text(encoding="utf-8")
    shader = shader.replace("// @FFX_A@", (FSR / "ffx_a.h").read_text(encoding="utf-8"))
    shader = shader.replace("// @FFX_FSR1@", (FSR / "ffx_fsr1.h").read_text(encoding="utf-8"))
    def array(name, source):
        data = source.encode("utf-8") + b"\0"
        return "static const char " + name + "[]={\n" + ",\n".join(
            ",".join(str(x) for x in data[i:i+32]) for i in range(0,len(data),32)) + "\n};\n"
    # Signed char narrowing is avoided: the vendored headers are ASCII.
    if not shader.isascii():
        raise ValueError("Shader must remain ASCII")
    easu = shader.replace("#version 450\n", "#version 450\n#define OTTER_EASU 1\n", 1)
    # Standalone validation uses explicit storage definitions and local size;
    # NCNN injects these when compiling the embedded shader at playback time.
    for name, source, fp16 in (("easu-fp16",easu,True), ("easu-fp32",easu,False),
                               ("rcas-fp32",shader,False)):
        source = source.replace("#version 450\n", "#version 450\n" +
            ("#define NCNN_fp16_storage 1\n#define sfp float16_t\n" if fp16 else
             "#define NCNN_fp16_storage 0\n#define sfp float\n"),1)
        source = source.replace("void main() {", "layout(local_size_x=8,local_size_y=8,local_size_z=1) in;\nvoid main() {",1)
        (path/(name+".comp")).write_text(source,encoding="utf-8",newline="\n")
    for name, data in {"rife.h":header, "rife.cpp":cpp, "plugin.cpp":plugin,
                       "otter_fsr.inc":(FSR/"vulkan.inc").read_text(encoding="utf-8"),
                       "otter_fsr_shaders.h":array("otter_easu",easu)+array("otter_rcas",shader)}.items():
        (path/name).write_text(data,encoding="utf-8",newline="\n")

if __name__ == "__main__":
    prepare(Path(sys.argv[1]).resolve())
