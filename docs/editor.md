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
3. El juego queda en pausa. A la izquierda está la barra del editor y
   abajo la barra de estado (reino elegido y casilla bajo el ratón), como
   en el editor original.

## La barra de la izquierda

- Arriba: **Seleccionar** (para elegir objetos del mapa) y **Borrar**
  (quita lo que pinches; la tecla Supr borra lo seleccionado).
- **Reino**: los cuadros de colores eligen el reino al que va lo que pones
  (el gris es la naturaleza).
- Abajo, las cuatro pestañas cambian la lista:
  - **Terreno**: elige un terreno y píntalo con el botón izquierdo pulsado.
    **Pincel** cambia el tamaño. También **Plantar árboles** y **Quitar
    árboles**.
  - **Edificios** y **Unidades**: elige la civilización, pincha un icono y
    luego los puntos del mapa. Los edificios salen ya construidos.
  - **Objetos**: oro, piedra, vacas y bancos de peces.
- La rueda del ratón sobre la barra mueve la lista.
- **Reglas** abre la ventana de reglas; **Mapa** abre la ventana con
  **Cambiar nombre**, **Guardar el mapa** y **Vaciar el mapa** (F7 también
  la abre).

El botón derecho del ratón termina la herramienta que estés usando.

## Copiar y girar unidades

- **Copiar**: con **Seleccionar** activo, mantén **Mayús (Shift)**, pincha
  una unidad (o edificio, oro…) y arrástrala: al soltar aparece una copia
  donde está el ratón, del mismo reino y mirando hacia el mismo lado.
- **Girar**: selecciona unidades y pulsa **R** (gira a la derecha) o
  **Mayús + R** (a la izquierda). Hay 8 direcciones.

## Las reglas

Funcionan como en el editor original: un **evento** es algo que pasa en la
partida; una **acción** es algo que hace el juego; una **regla** junta una
**condición** (con los eventos) y la lista de acciones que se hacen cuando
se cumple.

1. Pulsa **Reglas** en la barra.
2. Pestaña **Eventos** → **Nuevo**. Escribe el nombre (letras, números y
   `_`, sin espacios) y elige el **Tipo** con las flechas, por ejemplo
   *Objeto en la zona*. Rellena sus campos:
   - **Objetos**: *Estos objetos* (selecciona objetos en el mapa, cierra
     la ventana, vuelve y pulsa *Añadir seleccionados*) o *Por tipo* (clase,
     reinos y cuántos).
   - **Zona**: *Marcar en el mapa* cierra la ventana; arrastra el
     rectángulo en el mapa con el botón izquierdo y la ventana vuelve.
3. Pestaña **Acciones** → **Nuevo**. Elige el tipo (por ejemplo *Mostrar
   mensaje*) y escribe sus textos (clic en el campo, escribe; Intro termina,
   en textos largos hace salto de línea; Esc termina).
4. Abajo, **Nueva** crea una regla. En **Condición** escribe la expresión
   o pulsa **+ Evento** para añadir el evento elegido arriba (ejemplo:
   `Llegada && $oro > 100`). Con una acción elegida arriba, **Añadir** la
   pone en la regla; **Quitar**, **Subir** y **Bajar** ordenan la lista.
5. Guarda el mapa. Al jugarlo, la regla se ejecuta una vez cuando la
   condición se cumple (añade la acción *Mantener la regla* si quieres que
   se repita).

Hay los 8 tipos de evento y las 28 acciones del original (misiones,
diplomacia, victoria y derrota, mensajes, historias, crear unidades,
órdenes, mover la vista, tiempo, etc.).

## Salir

Esc → **Salir**. Guarda antes: lo que no esté guardado se pierde. Si ya
existe otro mapa con el mismo nombre, el nuevo se guarda como
`Nombre (2).wmp` para no pisarlo; al volver a guardar el mismo mapa se
sobrescribe su propio archivo.

## Lo que todavía no hace

- Editar las conversaciones (las de los mapas originales se conservan).
- Cambiar el tamaño de un mapa que ya existe.
- Diplomacia y recursos iniciales de cada reino (se usan los del mapa;
  se pueden cambiar con reglas).
