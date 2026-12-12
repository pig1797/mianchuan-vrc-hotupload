#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdint.h>
#include "LzmaEnc.h"
#include "Alloc.h"

typedef int (__cdecl *mc_lzma_progress_cb)(uint64_t in_pos, uint64_t out_pos, void *user_data);

typedef struct {
    ISeqInStream vt;
    HANDLE file;
    uint64_t remaining;
} McInput;

typedef struct {
    ISeqOutStream vt;
    HANDLE file;
    int failed;
} McOutput;

typedef struct {
    ICompressProgress vt;
    mc_lzma_progress_cb callback;
    void *user_data;
} McProgress;

static SRes mc_read_input(ISeqInStreamPtr vt, void *buffer, size_t *size) {
    McInput *in = (McInput *)vt;
    DWORD got = 0;
    DWORD wanted = (DWORD)(*size > 0x40000000u ? 0x40000000u : *size);
    if (wanted > in->remaining) wanted = (DWORD)in->remaining;
    *size = 0;
    if (!wanted) return SZ_OK;
    if (!ReadFile(in->file, buffer, wanted, &got, NULL)) return SZ_ERROR_READ;
    if (!got) return SZ_ERROR_INPUT_EOF;
    in->remaining -= got;
    *size = got;
    return SZ_OK;
}

static size_t mc_write_output(ISeqOutStreamPtr vt, const void *buffer, size_t size) {
    McOutput *out = (McOutput *)vt;
    size_t done = 0;
    while (done < size) {
        DWORD wrote = 0;
        DWORD wanted = (DWORD)(size - done > 0x40000000u ? 0x40000000u : size - done);
        if (!WriteFile(out->file, (const Byte *)buffer + done, wanted, &wrote, NULL) || !wrote) {
            out->failed = 1;
            break;
        }
        done += wrote;
    }
    return done;
}

static SRes mc_report_progress(ICompressProgressPtr vt, UInt64 in_pos, UInt64 out_pos) {
    McProgress *p = (McProgress *)vt;
    if (p->callback && p->callback(in_pos, out_pos, p->user_data)) {
        return SZ_ERROR_PROGRESS;
    }
    return SZ_OK;
}

int mc_lzma_encode_file(
    const wchar_t *source,
    uint64_t offset,
    uint64_t length,
    const wchar_t *destination,
    int threads,
    uint32_t dictionary,
    int fast_bytes,
    mc_lzma_progress_cb callback,
    void *user_data)
{
    McInput in = {{mc_read_input}, INVALID_HANDLE_VALUE, length};
    McOutput out = {{mc_write_output}, INVALID_HANDLE_VALUE, 0};
    McProgress progress = {{mc_report_progress}, callback, user_data};
    LARGE_INTEGER size, seek;
    CLzmaEncHandle encoder = NULL;
    CLzmaEncProps props;
    Byte properties[LZMA_PROPS_SIZE];
    SizeT properties_size = LZMA_PROPS_SIZE;
    int result = SZ_ERROR_PARAM;

    if (!source || !destination || !length || length > 0xffffffffu ||
        offset > (uint64_t)INT64_MAX || (threads != 1 && threads != 2) ||
        dictionary < 4096 || dictionary > (1u << 27) || fast_bytes < 5 || fast_bytes > 273) {
        return result;
    }

    in.file = CreateFileW(source, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                          FILE_ATTRIBUTE_NORMAL | FILE_FLAG_SEQUENTIAL_SCAN, NULL);
    if (in.file == INVALID_HANDLE_VALUE) return SZ_ERROR_READ;

    if (!GetFileSizeEx(in.file, &size) || offset > (uint64_t)size.QuadPart ||
        length > (uint64_t)size.QuadPart - offset) {
        goto cleanup;
    }

    seek.QuadPart = (LONGLONG)offset;
    if (!SetFilePointerEx(in.file, seek, NULL, FILE_BEGIN)) {
        result = SZ_ERROR_READ;
        goto cleanup;
    }

    out.file = CreateFileW(destination, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL | FILE_FLAG_SEQUENTIAL_SCAN, NULL);
    if (out.file == INVALID_HANDLE_VALUE) {
        result = SZ_ERROR_WRITE;
        goto cleanup;
    }

    LzmaEncProps_Init(&props);
    props.level = 5;
    props.dictSize = dictionary;
    props.lc = 3;
    props.lp = 0;
    props.pb = 2;
    props.algo = 1;
    props.btMode = 1;
    props.numHashBytes = 4;
    props.fb = fast_bytes;
    props.numThreads = threads;
    props.writeEndMark = 0;

    encoder = LzmaEnc_Create(&g_Alloc);
    if (!encoder) {
        result = SZ_ERROR_MEM;
        goto cleanup;
    }

    result = LzmaEnc_SetProps(encoder, &props);
    if (result != SZ_OK) goto cleanup;

    LzmaEnc_SetDataSize(encoder, length);
    result = LzmaEnc_WriteProperties(encoder, properties, &properties_size);
    if (result != SZ_OK) goto cleanup;

    if (mc_write_output(&out.vt, properties, properties_size) != properties_size) {
        result = SZ_ERROR_WRITE;
        goto cleanup;
    }

    result = LzmaEnc_Encode(encoder, &out.vt, &in.vt, &progress.vt, &g_Alloc, &g_Alloc);
    if (result == SZ_OK && (in.remaining || out.failed)) result = SZ_ERROR_WRITE;
    if (result == SZ_OK && !FlushFileBuffers(out.file)) result = SZ_ERROR_WRITE;

cleanup:
    if (encoder) LzmaEnc_Destroy(encoder, &g_Alloc, &g_Alloc);
    if (out.file != INVALID_HANDLE_VALUE) {
        CloseHandle(out.file);
        if (result != SZ_OK) DeleteFileW(destination);
    }
    CloseHandle(in.file);
    return result;
}
