# Editor de mapas de ReTzar

Con el editor puedes crear mapas nuevos o cambiar los que ya tienes. Los
mapas se guardan en la carpeta `Maps` que está al lado del juego
(`ReTzar.exe` / `ReTzar.dat`), así que no hace falta tener el Tzar
original. Un mapa guardado sale en **Mapa personalizado** y en las
partidas en red (los demás jugadores necesitan el mismo archivo en su
carpeta `Maps`).

## Empezar

1. Menú principal → **Un jugador** → **EDITOR DE MAPAS**.
2. En la lista:
   - **+ Mapa nuevo…** abre la pantalla del mapa aleatorio: elige tamaño,
     terreno (hierba, desierto…), número de reinos y recursos, y pulsa
     **EDITAR**. El mapa generado es el punto de partida.
   - O elige un mapa que ya existe y pulsa **EDITAR**.
3. El juego queda en pausa y se abre la ventana **EDITOR DE MAPAS**. F7 la
   vuelve a abrir cuando quieras.

## Las pestañas

- **Terreno**: elige un terreno (agua, arena, hierba…) y píntalo en el mapa
  con el botón izquierdo pulsado. **Pincel** cambia el tamaño (1, 2, 3, 5
  u 8 casillas). El juego arregla solo los bordes entre terrenos.
- **Naturaleza**: **Plantar árboles** y **Quitar árboles** se pintan igual
  que el terreno. **Borrar objetos** quita lo que pinches (unidades,
  edificios, oro, piedra…); la tecla Supr borra lo seleccionado. Los
  iconos ponen oro, piedra, vacas (del reino elegido) y bancos de peces.
- **Unidades** y **Edificios**: elige la civilización y el reino, pincha un
  icono y luego los puntos del mapa. Los edificios salen ya construidos.
  Los castillos marcan dónde empieza cada reino.
- **Mapa**: **Cambiar nombre** (escribe y pulsa Intro), **Guardar el mapa**
  y **Vaciar el mapa** (todo de un terreno, sin árboles ni objetos).

El botón derecho del ratón termina la herramienta que estés usando.

## Salir

Esc → **Salir**. Guarda antes: lo que no esté guardado se pierde. Si ya
existe otro mapa con el mismo nombre, el nuevo se guarda como
`Nombre (2).wmp` para no pisarlo; al volver a guardar el mismo mapa se
sobrescribe su propio archivo.

## Lo que todavía no hace

- Scripts, eventos y mensajes de misión (los mapas originales que los
  tienen los conservan al guardarlos, pero no se pueden cambiar).
- Cambiar el tamaño de un mapa que ya existe.
- Diplomacia y recursos iniciales de cada reino (se usan los del mapa).
