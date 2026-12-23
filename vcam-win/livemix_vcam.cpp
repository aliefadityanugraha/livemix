// Lightweight Windows DirectShow Virtual Camera filter ("LiveMix Virtual Camera").
// Reads NV12 frames from Local\LiveMixVirtualCamV1 written by LiveMix (app/src/vcam.rs).
// Zero external dependencies beyond the standard Windows SDK.

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <dshow.h>
#include <dvdmedia.h>
#include <initguid.h>
#include <string.h>
#include "livemix_vcam.h"

// MEDIASUBTYPE_NV12: {3231564E-0000-0010-8000-00AA00389B71}
DEFINE_GUID(CLSID_LM_NV12,
    0x3231564e, 0x0000, 0x0010, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71);

static HMODULE g_module = nullptr;
static LONG g_lock_count = 0;

static void fill_standby_nv12(BYTE* dst, UINT w, UINT h) {
    size_t y_size = (size_t)w * (size_t)h;
    memset(dst, 16, y_size);            // Black studio-range luma
    memset(dst + y_size, 128, y_size / 2); // Neutral chroma
}

static void scale_nv12(
    const BYTE* src, UINT sw, UINT sh,
    BYTE* dst, UINT dw, UINT dh
) {
    size_t sy_size = (size_t)sw * (size_t)sh;
    size_t dy_size = (size_t)dw * (size_t)dh;
    const BYTE* sy = src;
    const BYTE* suv = src + sy_size;
    BYTE* dy = dst;
    BYTE* duv = dst + dy_size;
    for (UINT y = 0; y < dh; ++y) {
        UINT sy_i = (UINT)(((UINT64)y * sh) / dh);
        const BYTE* srow = sy + (size_t)sy_i * sw;
        BYTE* drow = dy + (size_t)y * dw;
        for (UINT x = 0; x < dw; ++x) {
            UINT sx_i = (UINT)(((UINT64)x * sw) / dw);
            drow[x] = srow[sx_i];
        }
    }
    UINT sh2 = sh / 2, dh2 = dh / 2;
    UINT sw2 = sw / 2, dw2 = dw / 2;
    for (UINT y = 0; y < dh2; ++y) {
        UINT sy_i = (UINT)(((UINT64)y * sh2) / dh2);
        const BYTE* srow = suv + (size_t)sy_i * sw;
        BYTE* drow = duv + (size_t)y * dw;
        for (UINT x = 0; x < dw2; ++x) {
            UINT sx_i = (UINT)(((UINT64)x * sw2) / dw2);
            drow[x * 2] = srow[sx_i * 2];
            drow[x * 2 + 1] = srow[sx_i * 2 + 1];
        }
    }
}

static bool init_nv12_media_type(AM_MEDIA_TYPE* mt, UINT w, UINT h, UINT fps_num, UINT fps_den) {
    if (!mt) return false;
    ZeroMemory(mt, sizeof(*mt));
    VIDEOINFOHEADER* vih = (VIDEOINFOHEADER*)CoTaskMemAlloc(sizeof(VIDEOINFOHEADER));
    if (!vih) return false;
    ZeroMemory(vih, sizeof(*vih));
    vih->bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    vih->bmiHeader.biWidth = (LONG)w;
    vih->bmiHeader.biHeight = (LONG)h;
    vih->bmiHeader.biPlanes = 1;
    vih->bmiHeader.biBitCount = 12;
    vih->bmiHeader.biCompression = MAKEFOURCC('N', 'V', '1', '2');
    vih->bmiHeader.biSizeImage = (DWORD)((size_t)w * (size_t)h * 3u / 2u);
    if (fps_num == 0 || fps_den == 0) {
        fps_num = 30;
        fps_den = 1;
    }
    vih->AvgTimePerFrame = (REFERENCE_TIME)((10000000ULL * (UINT64)fps_den) / (UINT64)fps_num);
    vih->dwBitRate = (DWORD)((UINT64)vih->bmiHeader.biSizeImage * 8ULL * fps_num / fps_den);
    SetRect(&vih->rcSource, 0, 0, (LONG)w, (LONG)h);
    SetRect(&vih->rcTarget, 0, 0, (LONG)w, (LONG)h);

    mt->majortype = MEDIATYPE_Video;
    mt->subtype = CLSID_LM_NV12;
    mt->bFixedSizeSamples = TRUE;
    mt->bTemporalCompression = FALSE;
    mt->lSampleSize = vih->bmiHeader.biSizeImage;
    mt->formattype = FORMAT_VideoInfo;
    mt->cbFormat = sizeof(VIDEOINFOHEADER);
    mt->pbFormat = (BYTE*)vih;
    return true;
}

static void free_media_type(AM_MEDIA_TYPE* mt) {
    if (!mt) return;
    if (mt->cbFormat != 0 && mt->pbFormat != nullptr) {
        CoTaskMemFree(mt->pbFormat);
        mt->pbFormat = nullptr;
        mt->cbFormat = 0;
    }
    if (mt->pUnk) {
        mt->pUnk->Release();
        mt->pUnk = nullptr;
    }
}

static bool copy_media_type(AM_MEDIA_TYPE* dst, const AM_MEDIA_TYPE* src) {
    *dst = *src;
    if (src->cbFormat != 0 && src->pbFormat != nullptr) {
        dst->pbFormat = (BYTE*)CoTaskMemAlloc(src->cbFormat);
        if (!dst->pbFormat) return false;
        memcpy(dst->pbFormat, src->pbFormat, src->cbFormat);
    }
    if (dst->pUnk) dst->pUnk->AddRef();
    return true;
}

class LiveMixFilter;

class LiveMixPin : public IPin, public IAMStreamConfig, public IKsPropertySet {
public:
    LiveMixPin(LiveMixFilter* owner) : m_ref(1), m_owner(owner), m_width(1920), m_height(1080), m_fps_num(30), m_fps_den(1) {
        ZeroMemory(&m_mt, sizeof(m_mt));
        init_nv12_media_type(&m_mt, m_width, m_height, m_fps_num, m_fps_den);
    }
    ~LiveMixPin() {
        stop_thread();
        close_shm();
        if (m_connected) m_connected->Release();
        if (m_input_pin) m_input_pin->Release();
        if (m_alloc) m_alloc->Release();
        free_media_type(&m_mt);
    }

    // IUnknown
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IPin) { *ppv = static_cast<IPin*>(this); AddRef(); return S_OK; }
        if (riid == IID_IAMStreamConfig) { *ppv = static_cast<IAMStreamConfig*>(this); AddRef(); return S_OK; }
        if (riid == IID_IKsPropertySet) { *ppv = static_cast<IKsPropertySet*>(this); AddRef(); return S_OK; }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&m_ref); }
    STDMETHODIMP_(ULONG) Release() override {
        ULONG c = InterlockedDecrement(&m_ref);
        if (c == 0) delete this;
        return c;
    }

    // IPin
    STDMETHODIMP Connect(IPin* pReceivePin, const AM_MEDIA_TYPE* pmt) override {
        if (!pReceivePin) return E_POINTER;
        if (m_connected) return VFW_E_ALREADY_CONNECTED;
        AM_MEDIA_TYPE mt;
        if (pmt) {
            if (!copy_media_type(&mt, pmt)) return E_OUTOFMEMORY;
            if (QueryAccept(&mt) != S_OK) { free_media_type(&mt); return VFW_E_TYPE_NOT_ACCEPTED; }
        } else {
            if (!copy_media_type(&mt, &m_mt)) return E_OUTOFMEMORY;
        }
        HRESULT hr = pReceivePin->ReceiveConnection(this, &mt);
        if (FAILED(hr)) { free_media_type(&mt); return hr; }
        m_connected = pReceivePin;
        m_connected->AddRef();
        pReceivePin->QueryInterface(IID_IMemInputPin, (void**)&m_input_pin);
        if (m_input_pin) {
            m_input_pin->GetAllocator(&m_alloc);
            if (!m_alloc) {
                CoCreateInstance(CLSID_MemoryAllocator, nullptr, CLSCTX_INPROC_SERVER, IID_IMemAllocator, (void**)&m_alloc);
            }
            if (m_alloc) {
                ALLOCATOR_PROPERTIES req{}, actual{};
                req.cBuffers = 2;
                req.cbBuffer = (LONG)mt.lSampleSize;
                req.cbAlign = 16;
                m_alloc->SetProperties(&req, &actual);
                m_input_pin->NotifyAllocator(m_alloc, FALSE);
            }
        }
        free_media_type(&m_mt);
        m_mt = mt;
        return S_OK;
    }
    STDMETHODIMP ReceiveConnection(IPin*, const AM_MEDIA_TYPE*) override { return E_UNEXPECTED; }
    STDMETHODIMP Disconnect() override {
        stop_thread();
        if (m_alloc) { m_alloc->Release(); m_alloc = nullptr; }
        if (m_input_pin) { m_input_pin->Release(); m_input_pin = nullptr; }
        if (m_connected) { m_connected->Release(); m_connected = nullptr; return S_OK; }
        return S_FALSE;
    }
    STDMETHODIMP ConnectedTo(IPin** pPin) override {
        if (!pPin) return E_POINTER;
        if (!m_connected) { *pPin = nullptr; return VFW_E_NOT_CONNECTED; }
        *pPin = m_connected;
        m_connected->AddRef();
        return S_OK;
    }
    STDMETHODIMP ConnectionMediaType(AM_MEDIA_TYPE* pmt) override {
        if (!pmt) return E_POINTER;
        if (!m_connected) return VFW_E_NOT_CONNECTED;
        return copy_media_type(pmt, &m_mt) ? S_OK : E_OUTOFMEMORY;
    }
    STDMETHODIMP QueryPinInfo(PIN_INFO* pInfo) override;
    STDMETHODIMP QueryDirection(PIN_DIRECTION* pPinDir) override {
        if (!pPinDir) return E_POINTER;
        *pPinDir = PINDIR_OUTPUT;
        return S_OK;
    }
    STDMETHODIMP QueryId(LPWSTR* Id) override {
        if (!Id) return E_POINTER;
        *Id = (LPWSTR)CoTaskMemAlloc(sizeof(L"Capture"));
        if (!*Id) return E_OUTOFMEMORY;
        memcpy(*Id, L"Capture", sizeof(L"Capture"));
        return S_OK;
    }
    STDMETHODIMP QueryAccept(const AM_MEDIA_TYPE* pmt) override {
        if (!pmt) return E_POINTER;
        if (pmt->majortype != MEDIATYPE_Video || pmt->subtype != CLSID_LM_NV12) return S_FALSE;
        if (pmt->formattype != FORMAT_VideoInfo || !pmt->pbFormat) return S_FALSE;
        const VIDEOINFOHEADER* vih = (const VIDEOINFOHEADER*)pmt->pbFormat;
        if (vih->bmiHeader.biWidth <= 0 || vih->bmiHeader.biWidth > (LONG)LIVEMIX_VCAM_MAX_W) return S_FALSE;
        if (vih->bmiHeader.biHeight <= 0 || vih->bmiHeader.biHeight > (LONG)LIVEMIX_VCAM_MAX_H) return S_FALSE;
        return S_OK;
    }
    STDMETHODIMP EnumMediaTypes(IEnumMediaTypes** ppEnum) override;
    STDMETHODIMP QueryInternalConnections(IPin**, ULONG*) override { return E_NOTIMPL; }
    STDMETHODIMP EndOfStream() override { return S_OK; }
    STDMETHODIMP BeginFlush() override { return S_OK; }
    STDMETHODIMP EndFlush() override { return S_OK; }
    STDMETHODIMP NewSegment(REFERENCE_TIME, REFERENCE_TIME, double) override { return S_OK; }

    // IAMStreamConfig
    STDMETHODIMP SetFormat(AM_MEDIA_TYPE* pmt) override {
        if (!pmt) return E_POINTER;
        if (QueryAccept(pmt) != S_OK) return VFW_E_TYPE_NOT_ACCEPTED;
        VIDEOINFOHEADER* vih = (VIDEOINFOHEADER*)pmt->pbFormat;
        m_width = (UINT)vih->bmiHeader.biWidth;
        m_height = (UINT)vih->bmiHeader.biHeight;
        if (vih->AvgTimePerFrame > 0) {
            m_fps_num = (UINT)(10000000ULL / (UINT64)vih->AvgTimePerFrame);
            m_fps_den = 1;
        }
        free_media_type(&m_mt);
        return copy_media_type(&m_mt, pmt) ? S_OK : E_OUTOFMEMORY;
    }
    STDMETHODIMP GetFormat(AM_MEDIA_TYPE** ppmt) override {
        if (!ppmt) return E_POINTER;
        *ppmt = (AM_MEDIA_TYPE*)CoTaskMemAlloc(sizeof(AM_MEDIA_TYPE));
        if (!*ppmt) return E_OUTOFMEMORY;
        if (!copy_media_type(*ppmt, &m_mt)) { CoTaskMemFree(*ppmt); *ppmt = nullptr; return E_OUTOFMEMORY; }
        return S_OK;
    }
    STDMETHODIMP GetNumberOfCapabilities(int* piCount, int* piSize) override {
        if (!piCount || !piSize) return E_POINTER;
        *piCount = 2; // 1080p30 and 720p30
        *piSize = sizeof(VIDEO_STREAM_CONFIG_CAPS);
        return S_OK;
    }
    STDMETHODIMP GetStreamCaps(int iIndex, AM_MEDIA_TYPE** ppmt, BYTE* pSCC) override {
        if (!ppmt || !pSCC) return E_POINTER;
        if (iIndex < 0 || iIndex >= 2) return S_FALSE;
        UINT w = (iIndex == 0) ? 1920u : 1280u;
        UINT h = (iIndex == 0) ? 1080u : 720u;
        *ppmt = (AM_MEDIA_TYPE*)CoTaskMemAlloc(sizeof(AM_MEDIA_TYPE));
        if (!*ppmt) return E_OUTOFMEMORY;
        if (!init_nv12_media_type(*ppmt, w, h, 30, 1)) { CoTaskMemFree(*ppmt); *ppmt = nullptr; return E_OUTOFMEMORY; }
        VIDEO_STREAM_CONFIG_CAPS* caps = (VIDEO_STREAM_CONFIG_CAPS*)pSCC;
        ZeroMemory(caps, sizeof(*caps));
        caps->guid = FORMAT_VideoInfo;
        caps->InputSize.cx = (LONG)w;
        caps->InputSize.cy = (LONG)h;
        caps->MinCroppingSize.cx = 320;
        caps->MinCroppingSize.cy = 180;
        caps->MaxCroppingSize.cx = (LONG)LIVEMIX_VCAM_MAX_W;
        caps->MaxCroppingSize.cy = (LONG)LIVEMIX_VCAM_MAX_H;
        caps->MinOutputSize.cx = (LONG)w;
        caps->MinOutputSize.cy = (LONG)h;
        caps->MaxOutputSize.cx = (LONG)w;
        caps->MaxOutputSize.cy = (LONG)h;
        caps->MinFrameInterval = 166667; // 60 fps
        caps->MaxFrameInterval = 1000000; // 10 fps
        caps->MinBitsPerSecond = 1000000;
        caps->MaxBitsPerSecond = 100000000;
        return S_OK;
    }

    // IKsPropertySet
    STDMETHODIMP Set(REFGUID, DWORD, LPVOID, DWORD, LPVOID, DWORD) override { return E_NOTIMPL; }
    STDMETHODIMP Get(REFGUID guidPropSet, DWORD dwPropID, LPVOID, DWORD, LPVOID pPropData, DWORD cbPropData, DWORD* pcbReturned) override {
        if (guidPropSet != AMPROPSETID_Pin || dwPropID != AMPROPERTY_PIN_CATEGORY) return E_PROP_SET_UNSUPPORTED;
        if (!pPropData && !pcbReturned) return E_POINTER;
        if (pcbReturned) *pcbReturned = sizeof(GUID);
        if (!pPropData) return S_OK;
        if (cbPropData < sizeof(GUID)) return E_UNEXPECTED;
        *(GUID*)pPropData = PIN_CATEGORY_CAPTURE;
        return S_OK;
    }
    STDMETHODIMP QuerySupported(REFGUID guidPropSet, DWORD dwPropID, DWORD* pTypeSupport) override {
        if (guidPropSet != AMPROPSETID_Pin || dwPropID != AMPROPERTY_PIN_CATEGORY) return E_PROP_SET_UNSUPPORTED;
        if (pTypeSupport) *pTypeSupport = KSPROPERTY_SUPPORT_GET;
        return S_OK;
    }

    void start_thread() {
        if (m_thread || !m_connected || !m_input_pin || !m_alloc) return;
        m_alloc->Commit();
        m_running = TRUE;
        m_thread = CreateThread(nullptr, 0, &LiveMixPin::thread_proc, this, 0, nullptr);
    }
    void stop_thread() {
        if (!m_thread) return;
        m_running = FALSE;
        WaitForSingleObject(m_thread, 2000);
        CloseHandle(m_thread);
        m_thread = nullptr;
        if (m_alloc) m_alloc->Decommit();
    }

private:
    void open_shm() {
        if (m_shm_view) return;
        m_shm = OpenFileMappingW(FILE_MAP_READ, FALSE, LIVEMIX_VCAM_MAP_NAME);
        if (!m_shm) return;
        m_shm_view = (const BYTE*)MapViewOfFile(m_shm, FILE_MAP_READ, 0, 0, LIVEMIX_VCAM_MAP_SIZE);
        if (!m_shm_view) { CloseHandle(m_shm); m_shm = nullptr; }
    }
    void close_shm() {
        if (m_shm_view) { UnmapViewOfFile(m_shm_view); m_shm_view = nullptr; }
        if (m_shm) { CloseHandle(m_shm); m_shm = nullptr; }
    }

    static DWORD WINAPI thread_proc(LPVOID param) {
        LiveMixPin* self = (LiveMixPin*)param;
        REFERENCE_TIME rt_step = (REFERENCE_TIME)((10000000ULL * self->m_fps_den) / (self->m_fps_num ? self->m_fps_num : 30));
        REFERENCE_TIME rt = 0;
        DWORD tick_step = (DWORD)(1000u * self->m_fps_den / (self->m_fps_num ? self->m_fps_num : 30));
        if (tick_step < 10) tick_step = 33;
        while (self->m_running) {
            DWORD t0 = GetTickCount();
            IMediaSample* sample = nullptr;
            if (SUCCEEDED(self->m_alloc->GetBuffer(&sample, nullptr, nullptr, 0)) && sample) {
                BYTE* dst = nullptr;
                sample->GetPointer(&dst);
                LONG cap = sample->GetSize();
                size_t needed = (size_t)self->m_width * (size_t)self->m_height * 3u / 2u;
                if (dst && (size_t)cap >= needed) {
                    self->open_shm();
                    bool copied = false;
                    if (self->m_shm_view) {
                        const LiveMixVcamHeader* hdr = (const LiveMixVcamHeader*)self->m_shm_view;
                        if (hdr->magic == LIVEMIX_VCAM_MAGIC && hdr->version == LIVEMIX_VCAM_VERSION &&
                            hdr->width >= 2 && hdr->height >= 2 &&
                            hdr->width <= LIVEMIX_VCAM_MAX_W && hdr->height <= LIVEMIX_VCAM_MAX_H &&
                            hdr->seq > 0) {
                            for (int attempt = 0; attempt < 2 && !copied; ++attempt) {
                                UINT64 seq1 = hdr->seq;
                                MemoryBarrier();
                                UINT sw = hdr->width;
                                UINT sh = hdr->height;
                                UINT slot = hdr->active_slot % LIVEMIX_VCAM_SLOTS;
                                const BYTE* src = self->m_shm_view + LIVEMIX_VCAM_HDR_BYTES + (size_t)slot * LIVEMIX_VCAM_MAX_FRAME;
                                if (sw == self->m_width && sh == self->m_height) {
                                    memcpy(dst, src, needed);
                                } else {
                                    scale_nv12(src, sw, sh, dst, self->m_width, self->m_height);
                                }
                                MemoryBarrier();
                                if (hdr->seq == seq1) copied = true;
                            }
                        } else if (hdr->magic != LIVEMIX_VCAM_MAGIC) {
                            self->close_shm();
                        }
                    }
                    if (!copied) fill_standby_nv12(dst, self->m_width, self->m_height);
                    sample->SetActualDataLength((LONG)needed);
                    REFERENCE_TIME rt_end = rt + rt_step;
                    sample->SetTime(&rt, &rt_end);
                    sample->SetSyncPoint(TRUE);
                    self->m_input_pin->Receive(sample);
                    rt = rt_end;
                }
                sample->Release();
            }
            DWORD elapsed = GetTickCount() - t0;
            if (elapsed < tick_step) Sleep(tick_step - elapsed);
        }
        return 0;
    }

    LONG m_ref;
    LiveMixFilter* m_owner;
    IPin* m_connected = nullptr;
    IMemInputPin* m_input_pin = nullptr;
    IMemAllocator* m_alloc = nullptr;
    AM_MEDIA_TYPE m_mt;
    UINT m_width, m_height, m_fps_num, m_fps_den;
    volatile BOOL m_running = FALSE;
    HANDLE m_thread = nullptr;
    HANDLE m_shm = nullptr;
    const BYTE* m_shm_view = nullptr;
};

class LiveMixFilter : public IBaseFilter {
public:
    LiveMixFilter() : m_ref(1), m_state(State_Stopped), m_clock(nullptr), m_graph(nullptr) {
        InterlockedIncrement(&g_lock_count);
        m_pin = new LiveMixPin(this);
        m_name[0] = 0;
    }
    ~LiveMixFilter() {
        m_pin->stop_thread();
        m_pin->Release();
        if (m_clock) m_clock->Release();
        InterlockedDecrement(&g_lock_count);
    }

    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IPersist || riid == IID_IMediaFilter || riid == IID_IBaseFilter) {
            *ppv = static_cast<IBaseFilter*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&m_ref); }
    STDMETHODIMP_(ULONG) Release() override {
        ULONG c = InterlockedDecrement(&m_ref);
        if (c == 0) delete this;
        return c;
    }
    STDMETHODIMP GetClassID(CLSID* pClsID) override {
        if (!pClsID) return E_POINTER;
        *pClsID = CLSID_LiveMixVirtualCam;
        return S_OK;
    }
    STDMETHODIMP Stop() override { m_state = State_Stopped; m_pin->stop_thread(); return S_OK; }
    STDMETHODIMP Pause() override { m_state = State_Paused; return S_OK; }
    STDMETHODIMP Run(REFERENCE_TIME) override { m_state = State_Running; m_pin->start_thread(); return S_OK; }
    STDMETHODIMP GetState(DWORD, FILTER_STATE* State) override {
        if (!State) return E_POINTER;
        *State = m_state;
        return S_OK;
    }
    STDMETHODIMP SetSyncSource(IReferenceClock* pClock) override {
        if (m_clock) m_clock->Release();
        m_clock = pClock;
        if (m_clock) m_clock->AddRef();
        return S_OK;
    }
    STDMETHODIMP GetSyncSource(IReferenceClock** pClock) override {
        if (!pClock) return E_POINTER;
        *pClock = m_clock;
        if (m_clock) m_clock->AddRef();
        return S_OK;
    }
    STDMETHODIMP EnumPins(IEnumPins** ppEnum) override;
    STDMETHODIMP FindPin(LPCWSTR Id, IPin** ppPin) override {
        if (!ppPin) return E_POINTER;
        if (Id && wcscmp(Id, L"Capture") == 0) { *ppPin = m_pin; m_pin->AddRef(); return S_OK; }
        *ppPin = nullptr;
        return VFW_E_NOT_FOUND;
    }
    STDMETHODIMP QueryFilterInfo(FILTER_INFO* pInfo) override {
        if (!pInfo) return E_POINTER;
        wcsncpy_s(pInfo->achName, m_name, _TRUNCATE);
        pInfo->pGraph = m_graph;
        if (m_graph) m_graph->AddRef();
        return S_OK;
    }
    STDMETHODIMP JoinFilterGraph(IFilterGraph* pGraph, LPCWSTR pName) override {
        m_graph = pGraph;
        if (pName) wcsncpy_s(m_name, pName, _TRUNCATE);
        else m_name[0] = 0;
        return S_OK;
    }
    STDMETHODIMP QueryVendorInfo(LPWSTR* pVendorInfo) override {
        if (!pVendorInfo) return E_POINTER;
        *pVendorInfo = (LPWSTR)CoTaskMemAlloc(sizeof(L"LiveMix"));
        if (!*pVendorInfo) return E_OUTOFMEMORY;
        memcpy(*pVendorInfo, L"LiveMix", sizeof(L"LiveMix"));
        return S_OK;
    }

    LiveMixPin* pin() const { return m_pin; }

private:
    LONG m_ref;
    FILTER_STATE m_state;
    IReferenceClock* m_clock;
    IFilterGraph* m_graph;
    WCHAR m_name[128];
    LiveMixPin* m_pin;
};

class SinglePinEnum : public IEnumPins {
public:
    SinglePinEnum(IPin* pin) : m_ref(1), m_pin(pin), m_pos(0) { m_pin->AddRef(); }
    ~SinglePinEnum() { m_pin->Release(); }
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IEnumPins) { *ppv = this; AddRef(); return S_OK; }
        *ppv = nullptr; return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&m_ref); }
    STDMETHODIMP_(ULONG) Release() override { ULONG c = InterlockedDecrement(&m_ref); if (c == 0) delete this; return c; }
    STDMETHODIMP Next(ULONG cPins, IPin** ppPins, ULONG* pcFetched) override {
        if (!ppPins) return E_POINTER;
        ULONG fetched = 0;
        if (m_pos == 0 && cPins > 0) { ppPins[0] = m_pin; m_pin->AddRef(); m_pos = 1; fetched = 1; }
        if (pcFetched) *pcFetched = fetched;
        return (fetched == cPins) ? S_OK : S_FALSE;
    }
    STDMETHODIMP Skip(ULONG cPins) override { m_pos = (m_pos + cPins > 0) ? 1 : 0; return S_OK; }
    STDMETHODIMP Reset() override { m_pos = 0; return S_OK; }
    STDMETHODIMP Clone(IEnumPins** ppEnum) override {
        if (!ppEnum) return E_POINTER;
        *ppEnum = new SinglePinEnum(m_pin);
        return S_OK;
    }
private:
    LONG m_ref;
    IPin* m_pin;
    ULONG m_pos;
};

class Nv12MediaTypeEnum : public IEnumMediaTypes {
public:
    Nv12MediaTypeEnum() : m_ref(1), m_pos(0) {}
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IEnumMediaTypes) { *ppv = this; AddRef(); return S_OK; }
        *ppv = nullptr; return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&m_ref); }
    STDMETHODIMP_(ULONG) Release() override { ULONG c = InterlockedDecrement(&m_ref); if (c == 0) delete this; return c; }
    STDMETHODIMP Next(ULONG cTypes, AM_MEDIA_TYPE** ppTypes, ULONG* pcFetched) override {
        if (!ppTypes) return E_POINTER;
        ULONG fetched = 0;
        static const UINT kSizes[2][2] = { {1920, 1080}, {1280, 720} };
        while (fetched < cTypes && m_pos < 2) {
            AM_MEDIA_TYPE* mt = (AM_MEDIA_TYPE*)CoTaskMemAlloc(sizeof(AM_MEDIA_TYPE));
            if (!mt) break;
            init_nv12_media_type(mt, kSizes[m_pos][0], kSizes[m_pos][1], 30, 1);
            ppTypes[fetched++] = mt;
            m_pos++;
        }
        if (pcFetched) *pcFetched = fetched;
        return (fetched == cTypes) ? S_OK : S_FALSE;
    }
    STDMETHODIMP Skip(ULONG cTypes) override { m_pos = (m_pos + cTypes > 2) ? 2 : m_pos + cTypes; return S_OK; }
    STDMETHODIMP Reset() override { m_pos = 0; return S_OK; }
    STDMETHODIMP Clone(IEnumMediaTypes** ppEnum) override {
        if (!ppEnum) return E_POINTER;
        auto* e = new Nv12MediaTypeEnum();
        e->m_pos = m_pos;
        *ppEnum = e;
        return S_OK;
    }
private:
    LONG m_ref;
    ULONG m_pos;
};

STDMETHODIMP LiveMixPin::QueryPinInfo(PIN_INFO* pInfo) {
    if (!pInfo) return E_POINTER;
    pInfo->pFilter = m_owner;
    if (m_owner) m_owner->AddRef();
    pInfo->dir = PINDIR_OUTPUT;
    wcsncpy_s(pInfo->achName, L"Capture", _TRUNCATE);
    return S_OK;
}
STDMETHODIMP LiveMixPin::EnumMediaTypes(IEnumMediaTypes** ppEnum) {
    if (!ppEnum) return E_POINTER;
    *ppEnum = new Nv12MediaTypeEnum();
    return S_OK;
}
STDMETHODIMP LiveMixFilter::EnumPins(IEnumPins** ppEnum) {
    if (!ppEnum) return E_POINTER;
    *ppEnum = new SinglePinEnum(m_pin);
    return S_OK;
}

class LiveMixClassFactory : public IClassFactory {
public:
    LiveMixClassFactory() : m_ref(1) { InterlockedIncrement(&g_lock_count); }
    ~LiveMixClassFactory() { InterlockedDecrement(&g_lock_count); }
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == IID_IClassFactory) { *ppv = this; AddRef(); return S_OK; }
        *ppv = nullptr; return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return InterlockedIncrement(&m_ref); }
    STDMETHODIMP_(ULONG) Release() override { ULONG c = InterlockedDecrement(&m_ref); if (c == 0) delete this; return c; }
    STDMETHODIMP CreateInstance(IUnknown* pUnkOuter, REFIID riid, void** ppv) override {
        if (pUnkOuter) return CLASS_E_NOAGGREGATION;
        auto* filter = new LiveMixFilter();
        HRESULT hr = filter->QueryInterface(riid, ppv);
        filter->Release();
        return hr;
    }
    STDMETHODIMP LockServer(BOOL fLock) override {
        if (fLock) InterlockedIncrement(&g_lock_count);
        else InterlockedDecrement(&g_lock_count);
        return S_OK;
    }
private:
    LONG m_ref;
};

BOOL APIENTRY DllMain(HMODULE hModule, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_module = hModule;
        DisableThreadLibraryCalls(hModule);
    }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID rclsid, REFIID riid, void** ppv) {
    if (rclsid != CLSID_LiveMixVirtualCam) return CLASS_E_CLASSNOTAVAILABLE;
    auto* factory = new LiveMixClassFactory();
    HRESULT hr = factory->QueryInterface(riid, ppv);
    factory->Release();
    return hr;
}

STDAPI DllCanUnloadNow() {
    return (g_lock_count == 0) ? S_OK : S_FALSE;
}

static HRESULT set_reg_str(HKEY root, const WCHAR* subkey, const WCHAR* value_name, const WCHAR* data) {
    HKEY hk = nullptr;
    LONG rc = RegCreateKeyExW(root, subkey, 0, nullptr, 0, KEY_WRITE, nullptr, &hk, nullptr);
    if (rc != ERROR_SUCCESS) return HRESULT_FROM_WIN32(rc);
    rc = RegSetValueExW(hk, value_name, 0, REG_SZ, (const BYTE*)data, (DWORD)((wcslen(data) + 1) * sizeof(WCHAR)));
    RegCloseKey(hk);
    return HRESULT_FROM_WIN32(rc);
}

STDAPI DllRegisterServer() {
    WCHAR path[MAX_PATH] = {};
    if (!GetModuleFileNameW(g_module, path, MAX_PATH)) return HRESULT_FROM_WIN32(GetLastError());

    const WCHAR* clsid_key = L"CLSID\\" LIVEMIX_VCAM_CLSID_STR;
    const WCHAR* inproc_key = L"CLSID\\" LIVEMIX_VCAM_CLSID_STR L"\\InprocServer32";
    HRESULT hr = set_reg_str(HKEY_CLASSES_ROOT, clsid_key, nullptr, LIVEMIX_VCAM_FRIENDLY);
    if (FAILED(hr)) return hr;
    hr = set_reg_str(HKEY_CLASSES_ROOT, inproc_key, nullptr, path);
    if (FAILED(hr)) return hr;
    hr = set_reg_str(HKEY_CLASSES_ROOT, inproc_key, L"ThreadingModel", L"Both");
    if (FAILED(hr)) return hr;

    IFilterMapper2* mapper = nullptr;
    hr = CoInitialize(nullptr);
    bool uninit = SUCCEEDED(hr);
    hr = CoCreateInstance(CLSID_FilterMapper2, nullptr, CLSCTX_INPROC_SERVER, IID_IFilterMapper2, (void**)&mapper);
    if (SUCCEEDED(hr) && mapper) {
        REGPINTYPES pin_types = { &MEDIATYPE_Video, &CLSID_LM_NV12 };
        REGFILTERPINS2 pin{};
        pin.dwFlags = REG_PINFLAG_B_OUTPUT;
        pin.cInstances = 1;
        pin.nMediaTypes = 1;
        pin.lpMediaType = &pin_types;
        pin.clsPinCategory = &PIN_CATEGORY_CAPTURE;
        REGFILTER2 rf{};
        rf.dwVersion = 2;
        rf.dwMerit = MERIT_DO_NOT_USE;
        rf.cPins2 = 1;
        rf.rgPins2 = &pin;
        hr = mapper->RegisterFilter(CLSID_LiveMixVirtualCam, LIVEMIX_VCAM_FRIENDLY, nullptr, &CLSID_VideoInputDeviceCategory, LIVEMIX_VCAM_FRIENDLY, &rf);
        mapper->Release();
    }
    if (uninit) CoUninitialize();
    return hr;
}

STDAPI DllUnregisterServer() {
    IFilterMapper2* mapper = nullptr;
    HRESULT hr = CoInitialize(nullptr);
    bool uninit = SUCCEEDED(hr);
    if (SUCCEEDED(CoCreateInstance(CLSID_FilterMapper2, nullptr, CLSCTX_INPROC_SERVER, IID_IFilterMapper2, (void**)&mapper)) && mapper) {
        mapper->UnregisterFilter(&CLSID_VideoInputDeviceCategory, LIVEMIX_VCAM_FRIENDLY, CLSID_LiveMixVirtualCam);
        mapper->Release();
    }
    if (uninit) CoUninitialize();
    RegDeleteKeyW(HKEY_CLASSES_ROOT, L"CLSID\\" LIVEMIX_VCAM_CLSID_STR L"\\InprocServer32");
    RegDeleteKeyW(HKEY_CLASSES_ROOT, L"CLSID\\" LIVEMIX_VCAM_CLSID_STR);
    return S_OK;
}
