#pragma once
#include <cstdint>

struct NativePane {
    std::uint32_t window;
    void *connection;
    std::int32_t screen;
};

extern "C" bool trame_embed_pane(NativePane *out);
extern "C" void trame_place_pane(int x, int y, int width, int height);
extern "C" void trame_show_pane(bool visible);
