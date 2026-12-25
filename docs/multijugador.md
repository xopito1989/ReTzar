# Partidas en red de ReTzar

Las partidas en red funcionan con un servidor de salas: los jugadores se
conectan a él, ven las salas abiertas, entran en una y juegan. El servidor
reparte las órdenes de cada jugador en turnos de 0,1 segundos; cada juego
simula la partida entera por su cuenta y comprueba cada 2 segundos que
todos ven lo mismo.

## Jugar

1. Menú principal → **Multijugador**.
2. Escribe en **Servidor** la dirección del servidor (IP o nombre; el
   puerto por defecto es 47600, otro se escribe así: `mi.servidor.com:5000`).
3. **BUSCAR** muestra las salas. Elige una y pulsa **UNIRSE** (si tiene
   contraseña, escríbela antes en **Contraseña**).
4. O pulsa **CREAR** para abrir tu propia sala. Con contraseña la sala es
   privada: solo entra quien la sepa.
5. En la sala, cada uno elige su color, su civilización y su equipo, y pulsa
   **ESTOY LISTO**. Cuando todas las luces están en verde, el anfitrión pulsa
   **JUGAR**. Más abajo está [todo lo de la sala](#la-sala).
6. Durante la partida, Enter abre el chat.
7. La tecla **Pausa** para la partida para todos; cualquiera la reanuda con
   la misma tecla. Mientras tanto nadie puede hacer nada en la partida, salvo
   escribir en el chat.
8. Para darte por vencido, abre el menú de la partida y pulsa **RENDIRSE**.
   Pierdes el control de tus unidades. Si solo erais dos, gana el otro y los
   dos veis el mapa entero, sin niebla. Si sois más, los demás siguen jugando y
   tú puedes mirar y usar el chat hasta que pulses **DESCONECTAR** en ese mismo
   menú; ahí termina la partida para ti, con el mapa entero, la repetición y
   las estadísticas.

En todas las casillas de texto se puede pegar con **Ctrl+V**.

## La sala

Cada fila es un puesto: la luz (verde, listo; roja, todavía no), el color, el
nombre, la civilización y el equipo. En la tuya, un clic en el color o en el
equipo lo cambia. Con la flecha de un puesto **DISPONIBLE** te sientas en él.
Dos jugadores con el mismo número de equipo son aliados; sin número, cada uno
va por su cuenta.

El anfitrión decide además:

- **Quién juega en cada puesto**: un clic en el nombre pasa de DISPONIBLE a
  ORDENADOR y a DESACTIVADO. Los puestos disponibles en los que no se sienta
  nadie no juegan. El icono del ordenador elige cómo se comporta.
- **La partida**, con **DETALLES**. A la derecha de la sala todos ven lo que ha
  elegido. Si la cambia, los demás tienen que volver a pulsar ESTOY LISTO.

### Detalles de la partida

- **MAPA ALEATORIO**: tamaño, tipo, terreno, recursos, torres, objetos
  mágicos, animales, montañas y puertas mágicas.
- **MISIÓN EXISTENTE**: la lista de los mapas, también los tuyos (los de la
  carpeta `Maps`). Con **Detalles predefinidos** en verde se juega el mapa tal
  como es; en rojo, cada uno empieza con un castillo y campesinos, y puedes
  cambiar los parámetros de la partida.
- **PARTIDA**: tipo, dificultad, recursos iniciales, límite de población,
  condición de victoria, sin niebla y explorar.
- **REGLAS**, una bombilla cada una (verde, sí; roja, no):
  - **Máximo 2 catapultas**: en verde, cada jugador puede tener 2 a la vez,
    sumando balistas, catapultas y catapultas pesadas. En rojo no hay límite.
  - **Magia**: en rojo no se puede construir la torre mágica ni hay magos,
    tampoco para el ordenador. Los sacerdotes y los objetos mágicos siguen.
  - **Compartir recursos**: en rojo, los aliados ni comparten recursos ni se
    mandan tributos.
  - **Torres dentro del límite de población**: en verde, cada torre ocupa un
    puesto de la población.
  - **Asistente IA**: en verde se puede pedir ayuda al ordenador con las
    órdenes `AI` del chat.
  - **Rendición de la IA**: en verde, el ordenador se rinde cuando va perdiendo.

Abajo a la izquierda se explica la opción que señalas. La próxima sala que
crees empieza con los últimos parámetros que aceptaste.

## Montar el servidor

Hay tres maneras, de la más cómoda a la más sencilla:

- **Un servidor propio siempre encendido** (un VPS barato o un PC de casa):
  ejecuta `retzar-server` (o `retzar-server.exe`). Abre el puerto TCP 47600
  en el cortafuegos y, si está en casa, redirígelo en el router a ese PC.
  Todos escriben la IP pública o el dominio de ese ordenador.
  Opciones: `--port PUERTO`, `--bind DIRECCIÓN`.
- **Desde el propio juego**: en la pantalla Multijugador pulsa
  **SERVIDOR EN ESTE PC**. Ese juego hace de servidor mientras está abierto;
  los demás escriben tu IP pública (con el puerto 47600 abierto en el router).
- **Hamachi o Radmin VPN**: igual que la anterior, pero los demás escriben
  tu IP de Hamachi/Radmin y no hace falta tocar el router.

Todos los jugadores deben tener la misma versión de ReTzar; el servidor
rechaza versiones distintas.

Si Windows no deja escribir en la carpeta de ReTzar (por ejemplo, dentro de
«Archivos de programa»), las opciones y las partidas se guardan en
`%APPDATA%\ReTzar`; en Linux, en `~/.local/share/ReTzar`.

## Mapas propios

Pon los mapas (`.wmp`) en una carpeta `Maps` junto a `ReTzar.exe` (al lado
de `ReTzar.dat`). Salen en **Misión existente**, después de los que trae
`ReTzar.dat`. Para jugarlos en red, todos los jugadores necesitan el mismo
archivo en su carpeta `Maps`; a quien le falte, el juego se lo dice.

## Límites conocidos

- Las partidas en red no se guardan ni se cargan.
- Si un jugador se desconecta, los demás siguen y su reino se queda quieto.
- Si aparece el aviso de partida desincronizada, avisad: es un fallo que
  hay que corregir.
