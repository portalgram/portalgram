#pragma once
#include <QtCore/QTimer>
#include <QtCore/QCoreApplication>
#include <QtCore/QBuffer>
#include <QtGui/QPixmap>
#include <QtCore/QPointer>
#include <QtWidgets/QWidget>
#include <windows.h>
#include <memory>

namespace PortalBridge {
inline bool enabled() {
    static const auto active = qEnvironmentVariableIsSet("PORTALGRAM_PIPE")
        && GetFileType(GetStdHandle(STD_INPUT_HANDLE)) == FILE_TYPE_PIPE
        && GetFileType(GetStdHandle(STD_OUTPUT_HANDLE)) == FILE_TYPE_PIPE;
    return active;
}

inline void publish(QByteArray event) {
    if (!enabled()) return;
    event.append('\n');
    DWORD written = 0;
    WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), event.constData(),
        DWORD(event.size()), &written, nullptr);
    event.fill(0);
}

inline void restore(QWidget *step) {
    step->window()->setWindowOpacity(1.0);
    step->window()->showNormal();
    step->window()->raise();
    step->window()->activateWindow();
    publish("PG:NATIVE");
}

inline QPointer<QWidget> current;

template <typename Handler>
void listen(QWidget *step, QByteArray state, Handler handle) {
    if (!enabled()) return;
    current = step;
    step->window()->setWindowOpacity(0.0);
    publish(state);

    auto timer = new QTimer(step);
    const auto pending = std::make_shared<QByteArray>();
    QObject::connect(timer, &QTimer::timeout, step, [=] {
        if (current != step) {
            timer->stop();
            return;
        }
        const auto input = GetStdHandle(STD_INPUT_HANDLE);
        DWORD available = 0;
        if (!PeekNamedPipe(input, nullptr, 0, nullptr, &available, nullptr)) {
            timer->stop();
            QCoreApplication::quit();
            return;
        }
        if (!available) return;

        auto &line = *pending;
        QByteArray incoming;
        incoming.resize(std::min<DWORD>(available,32832));
        DWORD count=0;
        if(!ReadFile(input,incoming.data(),DWORD(incoming.size()),&count,nullptr)) return;
        incoming.resize(count);
        for(const auto byte : incoming) {
            if(byte=='\n') {
                if(line=="native") {
                    timer->stop();
                    restore(step);
                    line.fill(0);
                    line.clear();
                    return;
                }
                handle(line);
                line.fill(0);
                line.clear();
                if(current!=step) {timer->stop();return;}
            } else {
                if(line.size()>=32832) {timer->stop();restore(step);return;}
                line.append(byte);
            }
        }
        incoming.fill(0);
    });
    timer->start(8);
}
} // namespace PortalBridge
