// ViceDeck - Roadster effects in the game's own address space.
// License: GNU Affero General Public License v3 with additional terms.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdint>
#include <cstring>

// These tiny stores happen for every nozzle. Keep the fault boundary local to
// the effect data, never around a game call. The game owns both pools.
static int data_fault(unsigned long code) {
    return code == EXCEPTION_ACCESS_VIOLATION || code == EXCEPTION_IN_PAGE_ERROR
        ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH;
}

extern "C" bool vd_roadster_note(volatile uint8_t* note, const uint64_t* key, uint32_t handle, bool mark) {
    __try {
        const auto* words = reinterpret_cast<volatile const uint64_t*>(note);
        if (words[0] != key[0] || words[1] != key[1] || words[2] != key[2] ||
            *reinterpret_cast<volatile const uint32_t*>(note + 0x18) != handle)
            return false;
        if (mark && !note[0x1c])
            note[0x1c] = 1;
        return true;
    } __except (data_fault(GetExceptionCode())) {
        return false;
    }
}

// Only a freshly obtained effect is passed here. The transform is fixed for
// attached jets and changes on each script tick for world-space effects.
extern "C" bool vd_roadster_set(uint8_t* effect, float size, const float* transform, bool attached) {
    __try {
        if (transform) {
            std::memcpy(effect + (attached ? 0x1d0 : 0x190), transform, 16 * sizeof(float));
            if (!attached)
                effect[0x400] = 2;
        }
        *reinterpret_cast<volatile float*>(effect + 0x35c) = size;
        return true;
    } __except (data_fault(GetExceptionCode())) {
        return false;
    }
}
