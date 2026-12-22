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
3. El juego queda en pausa. Como en el editor original, no salen el panel
   del jugador ni la barra de recursos: a la izquierda está la barra del
   editor (con el minimapa arriba) y abajo la barra de estado (reino
   elegido y casilla bajo el ratón).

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

## Seleccionar y editar objetos

- Con **Seleccionar** activo, arrastra un rectángulo en el mapa para
  seleccionar varias cosas a la vez (unidades de cualquier reino,
  edificios, oro…). Con Mayús se añaden a las que ya tenías.
- **Doble clic** en una unidad, edificio, mina de oro o piedra abre sus
  **Propiedades**: nombre y subtítulo (para héroes), salud, salud máxima,
  ataque, defensa, nivel, maná o la cantidad de oro/piedra. Pincha un
  campo, escribe y pulsa Intro. **Oculto hasta que una regla lo haga
  aparecer** esconde el objeto al empezar la partida, hasta la acción
  *Hacer aparecer el objeto*.

## Copiar y girar unidades

- **Copiar**: con **Seleccionar** activo, mantén **Mayús (Shift)**, pincha
  una unidad (o edificio, oro…) y arrástrala: al soltar aparece una copia
  donde está el ratón, del mismo reino y mirando hacia el mismo lado.
- **Girar**: selecciona unidades y pulsa **R** (gira a la derecha) o
  **Mayús + R** (a la izquierda). Hay 8 direcciones.

## Las reglas

Funcionan como en el editor original: un **suceso** es algo que pasa en la
partida; una **acción** es algo que hace el juego; una **regla** junta una
**condición** (con los sucesos) y la lista de acciones que se hacen cuando
se cumple.

1. Pulsa **Reglas** en la barra.
2. Pestaña **Sucesos** → **Nuevo**. Sale la lista con todos los tipos de
   suceso: elige uno (por ejemplo *Objeto en la zona*), escribe el nombre
   (letras, números y `_`, sin espacios) y pulsa **Aceptar**. Pinchando en
   el **Tipo** vuelve a salir la lista para cambiarlo. Rellena sus campos:
   - **Objetos**: *Estos objetos* (selecciona objetos en el mapa, cierra
     la ventana, vuelve y pulsa *Añadir seleccionados*) o *Por tipo* (clase,
     reinos y cuántos).
   - **Zona**: *Marcar en el mapa* cierra la ventana; arrastra el
     rectángulo en el mapa con el botón izquierdo y la ventana vuelve.
3. Pestaña **Acciones** → **Nuevo**. Elige el tipo en la lista (por
   ejemplo *Mostrar mensaje*), **Aceptar**, y escribe sus textos (clic en el campo, escribe; Intro termina,
   en textos largos hace salto de línea; Esc termina).
4. Abajo, **Nueva** crea una regla. En **Condición** escribe la expresión
   o pulsa **+ Suceso** para añadir el suceso elegido arriba (ejemplo:
   `Llegada && $oro > 100`). Con una acción elegida arriba, **Añadir** la
   pone en la regla; **Quitar**, **Subir** y **Bajar** ordenan la lista.
5. Guarda el mapa. Al jugarlo, la regla se ejecuta una vez cuando la
   condición se cumple (añade la acción *Mantener la regla* si quieres que
   se repita).

Están los 8 tipos de suceso y las 28 acciones del original (misiones,
diplomacia, victoria y derrota, mensajes, historias, crear unidades,
órdenes, mover la vista, tiempo, etc.).

## Hacer una campaña con tus mapas

Una campaña es una carpeta con mapas `.wmp` dentro de `Campaign`, al lado
de `ReTzar.dat`:

```
ReTzar.exe
ReTzar.dat
Campaign/
  Mi campaña/
    campaign.txt
    1 El principio.wmp
    2 El camino.wmp
```

- El número del principio del nombre da el orden (`10` va detrás de `9`).
- `campaign.txt` es opcional: la primera línea es el título y todo el
  texto, la descripción. Sin él, el título es el nombre de la carpeta.
  Guárdalo en UTF-8.
- La primera misión está abierta desde el principio. Para pasar a la
  siguiente, pon en una regla la acción *Cargar mapa* con el nombre del mapa,
  por ejemplo `MAPS\2 El camino.wmp`. La última termina con la acción de
  victoria.
- En las misiones con guion propio, usa la acción de estado del jugador
  para que solo las reglas decidan cuándo se gana o se pierde.

La campaña sale en **Un jugador** con las demás.

`retzar-clan-th` (`src/bin/retzar-clan-th`) es un ejemplo completo hecho
con código: seis misiones con conversaciones. Se genera con

```
retzar-clan-th --source ReTzar.dat --to "Campaign/El clan TH"
```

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
