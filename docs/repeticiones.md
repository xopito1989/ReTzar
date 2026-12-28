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
- **J** y **L**, o los botones de la barra, saltan 30 segundos atrás o adelante;
  **K** la detiene y la hace seguir. En un salto largo se ve el porcentaje que
  falta; mientras tanto la partida espera.
- **V** muestra todo el mapa, o solo lo que ve el jugador elegido.
- La cámara es tuya; las órdenes no hacen nada.
- «Reiniciar», en el menú de la partida, la empieza de nuevo.

## Elegir el punto de vista

Arriba hay un botón, **SELECCIONAR JUGADOR**, con el jugador cuya vista estás
viendo. Púlsalo y elige otro, también los del ordenador. Cambia todo lo que
ves: sus recursos y población, la zona que ha explorado hasta ese momento, su
niebla y los edificios enemigos que recuerda.

Si el jugador elegido tiene a alguien cerca de lo que hay en pantalla, la
cámara se queda ahí; si no, va a su base. La ventana de victoria o derrota
sigue siendo la de quien grabó la partida.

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
- Las demos `.wdm` del Tzar original usan otro formato y no aparecen en la
  lista.
