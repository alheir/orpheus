# orpheus

Reemplazo mínimo de Volume2 para Windows 11. Un exe residente en la bandeja, sin dependencias.

- **Rueda sobre la taskbar** (cualquier monitor): volumen ±2% con el flyout nativo.
- **Click izquierdo en el ícono**: vuelve a la salida anterior (auris ↔ parlantes).
- **Click derecho**: elegir salida/entrada, "Iniciar con Windows", salir.

```
cargo build --release   # -> target\release\orpheus.exe
```

Tip: deshabilitá las salidas que no usás (p. ej. el HDMI del monitor) en
Configuración > Sistema > Sonido > dispositivo > *No permitir*; así no aparecen.
