// Ponte minimo verso NVIDIA RTX Video Super Resolution (NGX) su D3D12, chiamato da rtx.rs.
// Registra la valutazione in una command list propria e la esegue sulla coda di wgpu,
// cosi l'ordine con il resto del frame e' garantito dalla coda stessa.
// Usa le intestazioni dell'NVIDIA RTX Video SDK (non incluse nel repo, vedi build.rs).
#include <windows.h>
#include <d3d12.h>
#include <nvsdk_ngx_helpers_vsr.h>

static ID3D12Device* g_dev;
static ID3D12CommandQueue* g_q;
static NVSDK_NGX_Parameter* g_p;
static NVSDK_NGX_Handle* g_h;
static ID3D12CommandAllocator* g_alloc[3];
static ID3D12GraphicsCommandList* g_list;
static ID3D12Fence* g_fence;
static UINT64 g_fv[3], g_cur;
static int g_i;
static HANDLE g_ev;

static void wait_for(UINT64 v) {
    if (g_fence->GetCompletedValue() < v) {
        g_fence->SetEventOnCompletion(v, g_ev);
        WaitForSingleObject(g_ev, 2000);
    }
}

extern "C" int gvsr_init(ID3D12Device* dev, ID3D12CommandQueue* q, const wchar_t* path, int* ngx) {
    NVSDK_NGX_Result r = NVSDK_NGX_D3D12_Init(0, path, dev);
    *ngx = (int)r;
    if (NVSDK_NGX_FAILED(r)) return -1;
    g_dev = dev; g_q = q; dev->AddRef(); q->AddRef();
    r = NVSDK_NGX_D3D12_GetCapabilityParameters(&g_p);
    *ngx = (int)r;
    if (NVSDK_NGX_FAILED(r)) return -2;
    int avail = 0;
    r = NVSDK_NGX_Parameter_GetI(g_p, NVSDK_NGX_Parameter_VSR_Available, &avail);
    *ngx = (int)r;
    if (!avail) return -3;
    for (auto& a : g_alloc)
        if (FAILED(dev->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(&a)))) return -5;
    if (FAILED(dev->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, g_alloc[0], nullptr, IID_PPV_ARGS(&g_list)))) return -5;
    if (FAILED(dev->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&g_fence)))) return -5;
    g_ev = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    NVSDK_NGX_Feature_Create_Params cp = {};
    r = NGX_D3D12_CREATE_VSR_EXT(g_list, 1, 1, &g_h, g_p, &cp);
    *ngx = (int)r;
    g_list->Close();
    if (NVSDK_NGX_FAILED(r)) return -4;
    ID3D12CommandList* l[] = { g_list };
    q->ExecuteCommandLists(1, l);
    q->Signal(g_fence, ++g_cur);
    g_fv[0] = g_cur;
    wait_for(g_cur);
    return 0;
}

extern "C" int gvsr_eval(ID3D12Resource* in, ID3D12Resource* out, unsigned iw, unsigned ih, unsigned ow, unsigned oh, int quality, int* ngx) {
    g_i = (g_i + 1) % 3;
    wait_for(g_fv[g_i]);
    g_alloc[g_i]->Reset();
    g_list->Reset(g_alloc[g_i], nullptr);
    NVSDK_NGX_D3D12_VSR_Eval_Params e = {};
    e.pInput = in;
    e.pOutput = out;
    e.InputSubrectSize.Width = iw; e.InputSubrectSize.Height = ih;
    e.OutputSubrectSize.Width = ow; e.OutputSubrectSize.Height = oh;
    e.QualityLevel = (NVSDK_NGX_VSR_QualityLevel)quality;
    NVSDK_NGX_Result r = NGX_D3D12_EVALUATE_VSR_EXT(g_list, g_h, g_p, &e);
    *ngx = (int)r;
    g_list->Close();
    if (NVSDK_NGX_FAILED(r)) return -1;
    ID3D12CommandList* l[] = { g_list };
    g_q->ExecuteCommandLists(1, l);
    g_q->Signal(g_fence, ++g_cur);
    g_fv[g_i] = g_cur;
    return 0;
}

extern "C" void gvsr_finish() { if (g_fence) wait_for(g_cur); }

extern "C" void gvsr_shutdown() {
    gvsr_finish();
    if (g_h) { NVSDK_NGX_D3D12_ReleaseFeature(g_h); g_h = nullptr; }
    if (g_p) { NVSDK_NGX_D3D12_DestroyParameters(g_p); g_p = nullptr; }
    if (g_dev) NVSDK_NGX_D3D12_Shutdown1(g_dev);
}
