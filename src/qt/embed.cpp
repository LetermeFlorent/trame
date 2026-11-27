#include "embed.h"

#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtGui/qguiapplication_platform.h>

namespace {
QWindow *pane = nullptr;
}

extern "C" bool trame_embed_pane(NativePane *out)
{
    auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>();
    if (!x11) {
        return false;
    }
    if (!pane) {
        QWindow *top = nullptr;
        for (QWindow *window : QGuiApplication::topLevelWindows()) {
            if (!window->parent()) {
                top = window;
                break;
            }
        }
        if (!top) {
            return false;
        }
        pane = new QWindow(top);
        pane->setFlag(Qt::WindowTransparentForInput);
        pane->create();
        pane->show();
    }
    out->window = static_cast<std::uint32_t>(pane->winId());
    out->connection = x11->connection();
    out->screen = 0;
    return true;
}

extern "C" void trame_show_pane(bool visible)
{
    if (pane) {
        pane->setVisible(visible);
    }
}

extern "C" void trame_place_pane(int x, int y, int width, int height)
{
    if (pane) {
        pane->setGeometry(x, y, width, height);
    }
}
