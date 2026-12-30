# Repeticiones de partidas

ReTzar graba las partidas en mapas aleatorios y las partidas en red. Las
misiones y las campañas de un jugador no se graban.

## La última partida: `Demos/tzar.wdm`

Al terminar una partida, y también al salir de ella, su repetición se guarda
en `Demos/tzar.wdm`, junto a la carpeta `saves`. Siempre es la última
partida grabada: la siguiente la sobrescribe. Si sales antes de que acabe, solo se
guarda si ha durado al menos un minuto de juego.

## Guardar una repetición aparte

- En la ventana de victoria o derrota, **GUARDAR REPETICIÓN**.
- O más tarde, en **Cargar partida → Demos**, **GUARDAR ÚLTIMA**.

Sale ya un nombre propuesto, que puedes cambiar, y se copia a
`Demos/<nombre>.wdm`. Si ya hay otra con ese nombre, la nueva se guarda con un
número detrás: ninguna se sobrescribe. Esos archivos se pueden
pasar a otra persona: basta con que los ponga en su carpeta `Demos`. Si la
partida se jugó en un mapa propio, también necesita ese mapa.

## Verla

**Un jugador → Cargar partida**, cambia el tipo a **Demos** con las flechas,
elige una y pulsa **Cargar**.

- **+** y **-** (también los del teclado numérico) cambian la velocidad:
  pausa, ×0,5, ×1, ×2, ×4 y ×8.
- La **barra de arriba** enseña por dónde va la partida y su duración. Un clic en
  ella lleva a ese momento, hacia delante o hacia atrás.
- **J** y **L**, o los botones ◀ y ▶ del panel lateral, saltan 30 segundos atrás o adelante;
  **K** la detiene y la hace seguir. En un salto largo se ve el porcentaje que
  falta; mientras tanto la partida espera.
- Debajo de los jugadores del panel hay dos parejas de gemas, verde para sí y
  roja para no. La primera es **explorar**: todo el territorio a la vista, o
  solo el que ha explorado el jugador elegido. La segunda es la **niebla**:
  puesta, como en la partida, o quitada de lo explorado. Un recuadro marca la
  que está en uso. No cambian nada de la partida grabada.
- **V** pone las dos a la vez para ver todo el mapa, y otra vez **V** vuelve a
  lo que ve el jugador elegido.
- La cámara es tuya; las órdenes no hacen nada.
- «Reiniciar», en el menú de la partida, la empieza de nuevo.

## Elegir el punto de vista

Arriba hay un botón, **SELECCIONAR JUGADOR**, con el jugador cuya vista estás
viendo. Púlsalo y elige otro, también los del ordenador. En el panel lateral,
debajo de las órdenes, hay además un botón para cada jugador, con el soldado
de su civilización y el cuadro de su color; el elegido lleva el borde rojo.
Cambia todo lo que
ves: sus recursos y población, la zona que ha explorado hasta ese momento, su
niebla y los edificios enemigos que recuerda.

Si el jugador elegido tiene a alguien cerca de lo que hay en pantalla, la
cámara se queda ahí; si no, va a su base. La ventana de victoria o derrota
sigue siendo la de quien grabó la partida.

En ventanas de menos de 720 puntos de alto no hay sitio bajo las órdenes: se
usan el botón y la barra de arriba.

## Lo que conviene saber

- La repetición no es un vídeo: guarda las órdenes y vuelve a jugar la
  partida con ellas. Por eso ocupa unos pocos KB y por eso hace falta la
  misma versión de ReTzar con la que se grabó. Para volver atrás parte de un
  momento anterior que tiene en memoria y repite las órdenes hasta el punto
  elegido. Si algo no coincide, el juego
  avisa.
- Una partida guardada y cargada sigue con su repetición desde el principio.
  Las guardadas con versiones anteriores a esta no la tienen, y al cargarlas
  no se graba nada.

## Las demos del Tzar original

Las demos grabadas con el Tzar de siempre (1.11 y 1.13b) también se ven aquí.
Copia los `.wdm` a la carpeta `Demos`, con el nombre que tengan, y salen en
**Cargar partida → Demos** detrás de las de ReTzar, con los jugadores y la
duración. Hace falta el archivo `ReTzar-original.dat` junto a `ReTzar.dat`.

No se convierten: las reproduce el propio programa original, que ReTzar hace
funcionar por dentro. Por eso cada orden se cumple como en su día. Las demos de
partidas en red llevan además la huella del mundo de cada jugador en cada paso, y
ReTzar la compara con la suya: si la partida se separa de la grabada, lo dice.
La versión no está escrita en el archivo; ReTzar prueba con la 1.11 y, si las
huellas no coinciden, sigue sola con la 1.13b.

- **J** y **L** saltan 30 segundos atrás y adelante, **K** o la barra espaciadora
  la detienen, **+** y **-** cambian la velocidad, de ×0,5 a ×32. Un clic en la
  línea lleva a ese momento.
- Volver atrás es casi inmediato en lo que ya se ha visto. Hacia delante hay que
  jugar todo lo que hay en medio, y en una partida larga tarda.
- **V** cambia entre la vista de quien grabó y la libre. Con la libre, el ratón
  y las flechas mueven el mapa como en el Tzar original.
- **Esc** sale.
- No tienen sonido.
- El archivo de la demo solo se lee, nunca se modifica. Si una demo original se
  llama `tzar.wdm`, el nombre de la última partida de ReTzar, pasa a llamarse
  `Tzar original.wdm` antes de grabar la siguiente.

`ReTzar-original.dat` se crea con `retzar-tools --crea-originale` a partir de
`Tzar.exe` y la carpeta `Packs` de cada versión. No está en este repositorio.
