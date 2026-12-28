# Partidas en red de ReTzar

En el menú principal, **VARIOS JUGADORES** ofrece dos maneras de conectarse:

- **ONLINE**: creas una partida o entras en la de otro con un clic. No hay que
  escribir direcciones IP, ni abrir puertos, ni usar Hamachi o Radmin VPN.
- **TCP/IP**: red local, Hamachi, Radmin VPN o una dirección que conozcas. Uno
  pone el servidor y los demás escriben su IP.

Las dos son independientes, y la partida es igual en ambas. El servidor
reparte las órdenes de cada jugador en turnos de 0,1 segundos; cada juego
simula la partida entera por su cuenta y comprueba cada 2 segundos que
todos ven lo mismo.

## Jugar ONLINE

La primera vez, comprueba que junto a `ReTzar.exe` están los archivos
`online.json` y `online-ca.pem` de tu grupo. Los da quien haya montado el
[servidor](servidor-online.md). Sin ellos, el juego dice que todavía no hay
servidor.

- **Entrar en una partida**: elige una de la lista y pulsa **UNIRSE**. La lista
  se actualiza sola; **ACTUALIZAR** la pide al momento. Se ve cuántos jugadores
  hay y si está esperando, completa o ya en juego.
- **Entrar en una partida privada**: escribe su **código de invitación** y pulsa
  **UNIRSE CON CÓDIGO**.
- **Crear una partida**: con **CREAR** eliges el nombre, cuántos jugadores
  caben, si es pública o privada, y **MAPA Y REGLAS**. Una partida privada no
  sale en la lista. Su código está arriba, en el título de la sala: dáselo a
  quien quieras invitar.

Dentro de la sala todo es igual en las dos maneras: está explicado
[más abajo](#la-sala).

## Jugar por TCP/IP

1. Menú principal → **VARIOS JUGADORES** → **TCP/IP**.
2. Escribe en **Servidor** la dirección del servidor (IP o nombre; el
   puerto por defecto es 47600, otro se escribe así: `mi.servidor.com:5000`).
   Si estáis en la misma red local, Hamachi o Radmin VPN, no hace falta: las
   partidas [salen solas en la lista](#partidas-de-la-red-local).
3. **BUSCAR** muestra las salas. Elige una y pulsa **UNIRSE** (si tiene
   contraseña, escríbela antes en **Contraseña**).
4. O pulsa **CREAR** para abrir tu propia sala. Con contraseña la sala es
   privada: solo entra quien la sepa.
5. En la sala, cada uno elige su color, su civilización y su equipo, y pulsa
   **ESTOY LISTO**, también el anfitrión. Cuando todas las bombillas están en
   verde, el anfitrión pulsa **JUGAR**, abajo a la izquierda. Más abajo está [todo lo de la sala](#la-sala).
6. Durante la partida, Enter abre el chat. También hay
   [sonidos para el chat](#sonidos-del-chat).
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

El nombre admite cualquier carácter del código ASCII, también los de **Alt** y
un número: con Alt izquierdo pulsado, escribe el código (Alt+155 es ø, Alt+174
es «, Alt+0167 es §) y suelta Alt. Sirve en todas las casillas y en el chat, y
también en Linux.

### Partidas de la red local

Mientras la lista está abierta, el juego busca cada pocos segundos los
servidores de tu red local, de Hamachi y de Radmin VPN, y añade sus partidas.
Al elegir una se ve la dirección en la que está; con **UNIRSE** u **OBSERVAR**
te conectas a ella sin escribir nada. **BUSCAR** repite la búsqueda al momento.

Solo se encuentran los servidores del puerto 47600. El cortafuegos de Windows
tiene que dejar pasar a ReTzar en el ordenador del servidor, por TCP y por UDP.
Si una partida no sale, escribe su IP en **Servidor**: para eso basta con TCP.

### Ver una partida como espectador

La lista dice de cada partida si está **disponible para jugar** o **en curso**, y
si admite espectadores. Elige una y pulsa **OBSERVAR**, debajo de su
información:

- Si todavía no ha empezado, esperas ahí mismo y entras cuando empiece. No
  ocupas ningún puesto.
- Si ya está en marcha, recibes la partida como está en ese momento y la sigues
  desde ahí.

El botón **ESPECTADOR**, arriba, elige el jugador del que se ven los recursos,
la población, los avisos y la diplomacia. Puedes seleccionar unidades y edificios
para mirarlos.

En la misma lista, cada jugador tiene su color, su civilización y dos gemas, una
para la **niebla** y otra para la **exploración**: verde, activada; roja,
desactivada. Un clic la cambia. El panel lateral tiene las mismas del jugador que
miras.

| Niebla | Exploración | Qué se ve |
| --- | --- | --- |
| activada | activada | Lo que ve ahora y, bajo la niebla, lo que ha explorado: lo mismo que en su pantalla |
| desactivada | activada | Todo lo que ha explorado, sin niebla |
| activada | desactivada | Solo lo que ve ahora |
| desactivada | desactivada | El mapa entero |

Al entrar están las dos desactivadas. Lo que eliges para un jugador se queda
mientras dure la partida, aunque mires a otros o ese jugador pierda o se vaya; el
que ha perdido sale tachado. Solo cambia tu pantalla: no se envía nada y ningún
jugador gana ni pierde visión.

De los ordenadores solo se conoce la exploración desde que entras a mirar.

Un espectador solo mira. No puede dar órdenes, construir, escribir en el chat ni
leerlo, mandar alertas, cambiar la diplomacia, parar la partida ni cambiar su
velocidad. Tampoco sale en las estadísticas ni en la sala. No es solo cosa de
los botones: el servidor descarta todo lo que mande quien entró a mirar. Y nadie
le espera: si su ordenador va lento o se desconecta, los jugadores no lo notan.

Para salir, abre el menú de la partida y sal de ella como de cualquier otra. Al
terminar, ves quién ha ganado y las estadísticas. Si los jugadores se van o se
corta la conexión, vuelves a la lista con un aviso y puedes entrar otra vez.

Caben 8 espectadores por partida. El anfitrión puede no admitir ninguno con
**Admitir espectadores**, en **DETALLES**. Con contraseña, al espectador también
se le pide. Las partidas ONLINE no tienen espectadores.

## La sala

La sala sigue abierta mientras el anfitrión esté en ella, aunque nadie toque
nada.

Cada fila es un puesto: la bombilla (verde, listo; roja, todavía no), el color, el
nombre, la civilización y el equipo. En la tuya, un clic en el color o en el
equipo lo cambia. Con la flecha de un puesto **DISPONIBLE** te sientas en él.
Dos jugadores con el mismo número de equipo son aliados; sin número, cada uno
va por su cuenta.

El anfitrión decide además:

- **Quién juega en cada puesto**: un clic en el nombre pasa de DISPONIBLE a
  ORDENADOR y a DESACTIVADO. Los puestos disponibles en los que no se sienta
  nadie no juegan. El icono del ordenador elige cómo se comporta.
- **La partida**, con **DETALLES**. A la derecha de la sala todos ven lo que ha
  elegido. Si la cambia, todos tienen que volver a pulsar ESTOY LISTO.

### Detalles de la partida

- **MAPA ALEATORIO**: tamaño, tipo, terreno, recursos, torres, objetos
  mágicos, animales, montañas y puertas mágicas. Además de los terrenos del
  juego están Otoño, Costas del mal, Valle desértico, Pradera (nueva),
  Meseta, Invierno (nuevo) y Tierras baldías.
- **MISIÓN EXISTENTE**: la lista de los mapas, también los tuyos (los de la
  carpeta `Maps`). Con **Detalles predefinidos** en verde se juega el mapa tal
  como es; en rojo, cada uno empieza con un castillo y campesinos, y puedes
  cambiar los parámetros de la partida.
- **PARTIDA**: tipo, dificultad, recursos iniciales, límite de población,
  condición de victoria, sin niebla y explorar. Debajo, la versión con la que
  se juega, una de las dos:
  - **1.11**: los precios, tiempos y fuerzas del juego original.
  - **1.13b**: los de esa versión, con otros precios, tiempos, vida, ataque y
    hechizos. El ordenador juega con las mismas tácticas que en la 1.11.
- **REGLAS**, una bombilla cada una (verde, sí; roja, no):
  - **Detalles predefinidos** (solo en MISIÓN EXISTENTE): en verde, las demás
    reglas quedan como son normalmente y no se pueden tocar. En rojo vuelven
    las que tenías.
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
  - **Admitir espectadores** (solo en TCP/IP): en rojo, nadie puede
    [mirar la partida](#ver-una-partida-como-espectador).

Abajo a la izquierda se explica la opción que señalas. La próxima sala que
crees empieza con los últimos parámetros que aceptaste.

## Si se corta la conexión

- El juego intenta volver a la partida él solo. Los demás te esperan 60
  segundos en cada corte, y 3 minutos como mucho en toda la partida; mientras,
  la partida está parada.
- Si se cierra el juego, ábrelo, entra en **VARIOS JUGADORES** y pulsa
  **VOLVER A LA PARTIDA**. Puedes hacerlo aunque los demás ya hayan seguido:
  recibes la partida como está en ese momento.
- Si un jugador se va, también el anfitrión, los demás siguen jugando.
- Si la partida de un ordenador deja de ser igual que la de los demás, el juego
  lo nota y la corrige con la de otro jugador. Sale un aviso y se sigue jugando.

## Sonidos del chat

Escribe en el chat `/` y un número, por ejemplo `/12`, en la sala o durante la
partida. Todos oyen el sonido y leen su frase. Los nuevos van del `/3` al `/59`;
`/0`, `/1` y `/2` son los del juego original. La lista está en `SONIDOS.txt`.

## Montar el servidor de TCP/IP

El del modo ONLINE es otro y tiene [su propia guía](servidor-online.md). Para
TCP/IP hay tres maneras, de la más cómoda a la más sencilla:

- **Un servidor propio siempre encendido** (un VPS barato o un PC de casa):
  ejecuta `retzar-server` (o `retzar-server.exe`). Abre el puerto TCP 47600
  en el cortafuegos y, si está en casa, redirígelo en el router a ese PC.
  Todos escriben la IP pública o el dominio de ese ordenador.
  Opciones: `--port PUERTO`, `--bind DIRECCIÓN`.
- **Desde el propio juego**: en la pantalla de TCP/IP pulsa
  **SERVIDOR EN ESTE PC**. Ese juego hace de servidor mientras está abierto;
  los demás escriben tu IP pública (con el puerto 47600 abierto en el router).
- **Hamachi o Radmin VPN**: igual que la anterior, pero los demás escriben
  tu IP de Hamachi/Radmin y no hace falta tocar el router.

Todos los jugadores deben tener la misma versión de ReTzar; el servidor
rechaza versiones distintas.

Si Windows no deja escribir en la carpeta de ReTzar (por ejemplo, dentro de
«Archivos de programa»), las opciones y las partidas se guardan en
`%APPDATA%\ReTzar`; en Linux, en `~/.local/share/ReTzar`.

## El archivo ReTzar-extra.dat

Los terrenos nuevos, la versión 1.13b y los sonidos del chat están en
`ReTzar-extra.dat`, que va junto a `ReTzar.dat`. Lo necesitan todos los
jugadores de una partida que los use. Sin él, el juego funciona igual, pero
sin esas tres cosas.

## Mapas propios

Pon los mapas (`.wmp`) en una carpeta `Maps` junto a `ReTzar.exe` (al lado
de `ReTzar.dat`). Salen en **Misión existente**, después de los que trae
`ReTzar.dat`. Para jugarlos en red, todos los jugadores necesitan el mismo
archivo en su carpeta `Maps`; a quien le falte, el juego se lo dice.

## Límites conocidos

- Las partidas en red no se guardan ni se cargan.
- Cuando un jugador se va o no vuelve, su reino se queda quieto.
- Para volver a una partida hace falta que siga en ella al menos otro jugador.
- Si se cierra el programa que hace de servidor (o el relay, en ONLINE), la
  partida se pierde.
- Con un `retzar-server` o un juego de antes de esta versión se puede jugar,
  pero sin volver a la partida ni corregirla.

## Historial de partidas

En la pantalla **Conexión**, **HISTORIAL** enseña las partidas jugadas contra
otras personas, online y por TCP/IP: fecha, mapa, jugadores con su civilización,
duración, resultado y estadísticas. Cada una guarda además su repetición, que se
ve desde ahí. Una partida cortada, porque se cerró el juego o se perdió la
conexión, queda como **interrumpida**. Están en la carpeta `Historial`, junto a
`Demos`.
