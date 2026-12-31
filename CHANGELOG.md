# Cambios de ReTzar

Todo lo que se ha hecho en este proyecto desde que empezó, de lo más nuevo a lo
más antiguo. La base es [ReTzar](https://github.com/ColCarlo/ReTzar), de
ColCarlo, una recreación libre de *Tzar: El poder de la Corona*; aquí solo
aparece lo que se ha añadido o cambiado sobre ella.

## 31 de diciembre de 2026: panel inferior, avisos, atajos y asiáticos

- **Panel inferior** del original (`SCREEN 800.BMP` y `SCREEN 1024.BMP`), que
  faltaba: Opciones, *Panel de mando*, **Abajo**. Vale para todas las
  resoluciones y para la interfaz clásica.
- **F12** quita solo la piedra de los paneles: los botones, el minimapa, los
  recursos y la población siguen en su sitio y funcionando.
- **Avisos del juego original** abajo a la izquierda: unidades creadas, edificios
  construidos, tecnologías descubiertas, mejoras, hechizos aprendidos y ataques.
  Si llegan muchos, se turnan y ninguno desaparece antes de poder leerlo.
- **Ctrl + clic derecho en pociones y libros**: la unidad se queda en la casilla de
  al lado y los usa desde ahí. Si desaparecen o no hay por dónde llegar, la orden
  se cancela.
- **Atajos de los edificios desde cualquier categoría** del menú de construir.
- **Las vacas se quedan quietas mientras las ordeñan**, aunque se les mande moverse;
  después cumplen la orden.
- **Esclavitud**: el campesino árabe cuesta 32 de comida y el botón lo dice (antes
  mostraba 40, aunque se cobraban 32). Ya no abarata a los campesinos de otras
  civilizaciones.
- **Texturas HD**: desaparece el borde cuadrado del fuego y de los demás efectos de
  luz.
- **Asiáticos en 1.13b**: la población llega a 300, de 10 en 10 desde 21. Sus dos
  tecnologías de población ya no se pueden pagar ni contar dos veces.
- **Almacén de provisiones** en la granja y en la Cámara de Comercio de los asiáticos
  en 1.13b: es la misma tecnología en los dos.
- En las partidas 1.13b los botones enseñan los menús, precios y requisitos de esa
  versión; antes enseñaban los de 1.11.
- Cambia el protocolo de red (25): todos los jugadores y el servidor deben actualizar.
  Las partidas guardadas y repeticiones anteriores siguen con sus reglas.

## 31 de diciembre de 2026: volver a una partida en red tras un cierre

- Si el juego se cerró durante una partida en red, al abrirlo **pregunta si
  quieres volver**. Con *Más tarde* sigue en VARIOS JUGADORES, VOLVER A LA PARTIDA.
- Se puede volver también si se cerró **mientras cargaba el mapa**.
- Si se cierra el juego que hacía de servidor (*SERVIDOR EN ESTE PC*), la partida ya
  no se pierde: a los demás se les queda parada, y sigue donde estaba cuando ese
  juego se abre otra vez. Lo mismo hace `retzar-server`.
- Los demás intentan volver durante 15 minutos; antes, 5.
- No cambia el protocolo de red.

## 31 de diciembre de 2026: aviso de versión nueva

- Al abrir el juego se mira si hay una versión nueva. Si la hay, un texto lo dice
  encima de **Buscar actualizaciones**. No se descarga nada hasta pulsar el botón.

## 31 de diciembre de 2026: menos memoria y aviso cuando falta

- El juego gasta **mucha menos memoria** en los mapas grandes: un mapa con cuatro
  jugadores y muchas unidades baja de 2,7 a 1,4 GB. Cada dibujo va una sola vez a
  la tarjeta gráfica, y el agua de las costas se dibuja debajo de la orilla en
  vez de repetirse dentro de cada casilla.
- Elegir un mapa en el menú ya no prepara todo su suelo para hacer la miniatura.
- Con el paquete HD, los dibujos se comprimen según se cargan.
- **Aviso cuando queda poca memoria**, en el menú y durante la partida, para
  poder cerrar otros programas a tiempo.
- Si no hay memoria para abrir un mapa, el juego lo dice y se queda en el menú.
- Si la memoria se acaba del todo, el juego espera un momento por si vuelve; si
  no, explica por qué se cierra y lo deja escrito en `retzar.log`. Lo mismo con
  los errores de la tarjeta gráfica, que antes cerraban el juego sin decir nada.

## 31 de diciembre de 2026: «Acceso denegado» al actualizar

- Si el juego está en una carpeta protegida, como *Archivos de programa*, **Buscar
  actualizaciones** pide permiso de administrador a Windows y se instala igual.
- Si aun así no se puede, una ventana explica qué hacer.
- Actualizar ya no falla cuando otra copia del juego o el servidor siguen abiertos
  desde la actualización anterior.

## 30 de diciembre de 2026: 18 correcciones y rendimiento

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión
(protocolo 24). Las repeticiones y las partidas guardadas anteriores siguen con
las reglas con las que se jugaron.*

**Red**

- Se quita el **modo espectador**. Las repeticiones y mirar la partida después de
  rendirse siguen igual.
- **Victoria del equipo**: en red y en las partidas sin guion propio, cuando no
  queda ningún enemigo ganan a la vez todos los aliados que siguen en pie.
- **Órdenes durante un corte**: van numeradas y se guardan hasta que el servidor
  las tiene. Al volver la conexión salen en su orden, sin perderse ni repetirse.
  El aviso de espera sale solo si el corte dura y no tapa el centro del mapa.
- **Chat**: los escudos escriben al propio equipo; las espadas, a los enemigos,
  también en los mapas que no dicen nada de la relación entre dos reinos.

**Campesinos y construcción**

- Quien termina un almacén junto a una mina de oro o de piedra se pone a
  trabajarla a los 10 segundos sin órdenes.
- Los leñadores siguen con otro árbol al que puedan llegar, aunque quede más
  lejos, repartidos entre los árboles.
- Quien construye cualquier edificio y pasa 2 minutos sin órdenes busca una tarea
  cerca: vacas, minas, campos o árboles.
- Al soltar **Mayús** desaparece la vista previa verde de la construcción en
  serie, y **Esc** ya no cierra el menú de construcción de los campesinos.

**Partida**

- **Alertas en el minimapa** donde atacan a tus unidades o edificios.
- **Visión Mágica**: 10 casillas durante 10 segundos; después vuelve la niebla.
- **Bendecir** y **Curar** usan su puntero original.
- **Objetos**: uno por casilla. Con el botón derecho se arrastran desde el
  inventario al suelo o a otra unidad propia o aliada que pueda llevarlos.
- **Gengis Khan, segundo mapa**: los héroes con los que empieza se eligen bien.

**Menús**

- **Opciones** se abre en la configuración del juego, y después va la de música.
- En el menú de la partida, **Salir** va justo debajo de **Estadísticas**.
- Los menús originales llenan la pantalla en resoluciones altas (Opciones >
  Pantalla > «Menús originales a tamaño de pantalla»).

**Rendimiento**

- **Tirones al mover el mapa**: el agua de las costas de todo el mapa se volvía a
  mandar a la tarjeta gráfica cuatro veces por segundo. Ahora solo la que se ve.
- **Tirones a velocidad alta**: el panel de la partida se redibujaba y se mandaba
  entero con cada paso del reloj. Ahora solo los trozos que cambian, y como mucho
  cinco veces por segundo por lo que hace el reloj; lo que hace el jugador se ve
  al momento.
- El dibujado de la partida ya no vuelve a ordenar los árboles de todo el mapa
  cada vez que se mueve una unidad, ni lee otra vez el terreno por cada árbol
  talado.
- **Ejércitos grandes**: buscar camino cuesta mucho menos, y quien no puede
  llegar lo sabe enseguida en lugar de recorrer medio mapa.

## 30 de diciembre de 2026: las pantallas que faltaban en HD

- **Relato**: el libro de la historia llena la pantalla, y su texto sube por la
  página a la vez que la voz. Sin tiempo, la letra se ajusta para que quepa todo.
- **Objetivos**, **mensajes** y **conversaciones** usan los nuevos dibujos. En las
  conversaciones una ventana sustituye a los bocadillos: arriba, quien habla y lo
  que dice; abajo, las respuestas. El altavoz calla las voces y un clic en el
  retrato lleva la vista a quien habla.
- **Esperar a los jugadores**: en una partida en red, una ventana dice a quién se
  espera, y cuántos segundos quedan si perdió la conexión, con *Desconectar*.
- Sin las imágenes nuevas en `Interfaz DE/ventanas`, esas pantallas son las
  originales.

## 30 de diciembre de 2026: secciones de Descargas

- Ya no están los botones **Todo** y **Mods de reglas**. La pantalla se abre en la
  primera sección que tenga algo.
- **Buscar actualizaciones** pasa al menú principal, abajo a la derecha, junto a
  la versión.

## 30 de diciembre de 2026: aviso de reinicio

- Al terminar de instalarse una actualización, una ventana avisa de que hay que
  **reiniciar el juego**, con *Reiniciar ahora* y *Más tarde*.

## 30 de diciembre de 2026: captura original y puentes de piedra

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión
(protocolo 23). Las repeticiones y las partidas guardadas anteriores siguen con
las reglas con las que se jugaron.*

- **Captura de edificios**: vuelve la del Tzar original. Un edificio que ya es de
  un reino solo cambia de dueño con la orden de capturar de los campesinos, nunca
  por acercarse. Los de naturaleza «Capturar» (banderín blanco) pasan al reino de
  la primera unidad que llega a una casilla de ellos, una sola vez; después son
  como los demás. Las ruinas y los portales mágicos vuelven a su regla original.
- **Puentes de piedra**: se anda por toda su superficie, se puede parar en
  cualquier casilla y se cruza en los dos sentidos a la vez. Quien está parado
  encima deja pasar, también las máquinas y los aliados; nadie da media vuelta por
  ver ocupada la salida ni se queda taponando el puente si va a otro sitio; y los
  puentes que acababan en una orilla que parecía tierra ya se unen a ella.
- **Puente en obras**: con campesinos elegidos, el puntero es el de construir en
  todas sus casillas, también sobre terreno sin explorar, y el clic derecho marca
  en verde las casillas que ocupa.

## 30 de diciembre de 2026: descargas y actualizaciones

- **Descargas** en la pantalla inicial, en lugar de *Cargar partida*, que sigue en
  *Un jugador*. Pantalla nueva con secciones: Gráficos, Interfaz, Mapas, Música y
  Mods de reglas (las dos últimas, vacías por ahora). Lo que se baja se instala
  solo, y se puede detener, continuar, activar, actualizar y eliminar.
- Primeros contenidos: el pack HD «Tzar HD – Medieval Remastered», los mapas
  *Islas de hielo*, *Valle del otoño*, *Costas del desierto* y *Tierra de ocho
  reyes*, **Árboles pequeños** y **Campesinos parados bien visibles**. Los dos
  últimos solo cambian lo que se ve: valen también en red.
- **Buscar actualizaciones**: el juego baja su versión nueva y la pone al
  reiniciar, sin tocar `ReTzar.dat`, las partidas ni las opciones.
- Las descargas y las actualizaciones pueden **cambiar de sitio** sin repartir el
  juego otra vez: prueba varias direcciones y recuerda las nuevas que lea.
- Las descargas pasan a GitLab, y la pantalla avisa si el sitio no responde o está
  ocupado.
- El botón del menú principal dice **VARIOS JUGADORES**, y en la sala la
  civilización se escribe **ASIÁTICO**.

## 30 de diciembre de 2026: demos del Tzar original

- **Cargar partida → Demos** muestra también las demos `.wdm` grabadas con el
  Tzar original, 1.11 y 1.13b, y las reproduce con el propio programa original,
  que ReTzar hace funcionar por dentro. Necesita `ReTzar-original.dat` junto a
  `ReTzar.dat`.
- Pausa, velocidad de ×0,5 a ×32, saltos de 30 segundos y a cualquier momento, y
  vista libre o la de quien grabó.
- Cada paso se compara con la huella que mandaron los jugadores; si la partida
  se separa de la grabada, se avisa.
- Los archivos de las demos nunca se modifican. Una demo original llamada
  `tzar.wdm` ya no se pierde al grabar la siguiente partida.
- Las repeticiones de ReTzar siguen igual.

## 30 de diciembre de 2026: jugabilidad, diplomacia, economía, unidades y construcción

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Mapas y economía**
- **Lucha a muerte en mapas aleatorios**: con recursos «Alto», los cuatro
  recursos son infinitos, se muestran con un «*» y no hay minas. Con «Pocos» y
  «Normal», cada base tiene una mina de oro y otra de piedra, las dos infinitas y
  a su alcance, y no hay más en el resto del mapa.
- **Barcos comerciantes**: todos menos los pesqueros comercian entre puertos,
  igual que los campesinos entre mercados. El oro que llevan se ve en su panel.
- **Campesinos asiáticos**: al comerciar llevan la carga de la animación original.

**Diplomacia**
- Compartir la visión, los recursos o el control de las unidades exige una alianza
  de los dos reinos. Con los demás, los botones están en gris y la orden no vale.
  Si la alianza se rompe, lo compartido se corta al momento.

**Unidades**
- **Invisibles**: el enemigo no las ve en el mapa ni en el minimapa, y no puede
  elegirlas ni atacarlas. Su dueño y los aliados sí las ven.
- **Espías**: descubren a la vez todas las unidades invisibles enemigas que están
  a su vista, también desde dentro de un edificio, un barco o una máquina.
- **Sacerdote asiático**: «Enseñar» sigue solo, como la curación, mientras tenga
  maná y haya a quién enseñar.
- **Curar**: sin «Medicina», los sacerdotes curan solo a una casilla.
- **Agrupaciones**: los grupos acaban en un círculo compacto, sin huecos.
- **Barcos en mejora**: no se mueven, no disparan ni aceptan órdenes hasta acabar.
  Cada nivel dispara más deprisa que el anterior.

**Edificios**
- **Puertas de madera**: ya no se pueden poner en el agua.
- **Captura**: un edificio que se puede capturar cambia de dueño en cuanto un
  campesino enemigo llega a una casilla de él, salvo que alguien lo defienda.
- **Portales mágicos**: tienen punto de reunión.
- **Puentes**: Ctrl los gira antes de colocarlos. Sobre un puente en obras, los
  campesinos solo muestran el puntero de construir.

**Manejo**
- **Espacio**: mientras se mantiene pulsado, la cámara sigue a lo seleccionado.
- La decoración del suelo no se puede seleccionar ni recibe órdenes.

## 29 de diciembre de 2026: ajustes de interfaz, estadísticas, tala y órdenes

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Interfaz**
- **Minimapa**: los cuadrados de las minas son un píxel más pequeños, con el
  mismo color y el mismo borde negro.
- **Teclas rápidas**: «Predeterminado» pregunta antes de restaurarlas. Con
  Cancelar no cambia nada; con Confirmar vuelven todas y se guardan al momento.
- **Ventanas**: las de chat, diplomacia y envío de recursos son un 14 % más
  pequeñas, con las mismas proporciones.
- **MENÚ**: el botón usa la letra medieval dorada del resto del juego.
- **Verde**: el del reino verde es más claro y limpio, en unidades, edificios y
  minimapa, para que no se pierda entre los árboles. El bosque no cambia.
- **Cronómetro (F4)**: cuenta siempre al ritmo del Tzar original, cuyos segundos
  duran un poco más: diez minutos suyos son doce y medio reales.

**Estadísticas**
- Botón **ESTADÍSTICAS** en el primer hueco del menú de la partida. Está siempre,
  en gris mientras se juega, y se activa solo cuando la partida ha terminado
  para todos. Vale también para las campañas.
- Datos nuevos: civilización, unidades creadas, edificios construidos y recursos
  gastados. En las partidas que empezaron con una versión anterior salen con una
  raya, porque entonces no se contaban.
- Los recursos se muestran con los iconos del propio juego junto a su número. Al
  pasar el puntero por encima se lee qué recurso es y de qué estadística.
- Salen los dos tiempos: el real y el de la partida, que es el del cronómetro.

**Partida**
- **Campesinos**: en los castillos se crean en 10 segundos reales, en lugar de 8.
  Los demás edificios y unidades no cambian.
- **Tala**: cada árbol se elige por su casilla del suelo. Basta con hacer clic en
  cualquier punto de ella, y no la tapa una unidad propia que esté al lado.
- **Órdenes bloqueadas**: una unidad que lleva unos cinco segundos sin avanzar de
  verdad deja la orden y se para, sin volver a intentarlo sola. No la deja quien
  avanza despacio, quien hace cola detrás de otros que avanzan o quien está
  dando un rodeo.
- **Seguir a otra unidad**: el grupo se queda alrededor de ella sin empujarse, va
  detrás cuando se mueve y lo deja si no hay camino hasta ella.

## 29 de diciembre de 2026: pack HD «Tzar HD – Medieval Remastered»

*Solo cambia lo que se ve. Las reglas, las colisiones, la selección y las
partidas en red son las mismas, y cada jugador elige su pack.*

**El primer pack de texturas completo**
- Terrenos, mar, costas, acantilados, edificios, murallas, unidades, animales,
  árboles, decoración, recursos, objetos y efectos, rehechos al doble de detalle
  sobre los dibujos del juego original: cada uno conserva su sitio, su tamaño,
  su forma, su animación y el color de su reino.
- Se elige en Opciones, Gráficos, **Paquete HD**. Con «No» vuelven los
  dibujos originales. La elección se guarda y el pack se carga al empezar o
  cargar la siguiente partida.
- El pack es una carpeta junto al juego, `hd-packs/tzar-hd-medieval-remastered`,
  y no está en este repositorio. Cualquier otro pack se añade igual, sin tocar
  el juego: véase [docs/hd-packs.md](docs/hd-packs.md).

**El cargador de packs**
- El pack se aplica también a lo que aparece durante la partida: unidades y
  edificios nuevos, obras, ruinas, flechas, hechizos, árboles talados y el
  dibujo que acompaña al puntero al construir. Antes solo cubría lo que había
  al cargar el mapa.
- Los bordes entre dos terrenos se funden sin escalones.
- El terreno y los dibujos grandes de un pack se comprimen en la tarjeta gráfica
  (BC7), sin perder nitidez en las unidades.
- `retzar-tools --hd-compact` deja un pack listo para jugar: cada fotograma se
  lee por separado, sin abrir hojas enteras en mitad de una batalla.

## 29 de diciembre de 2026: ajustes de formaciones, interfaz clásica, zoom y chat

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

- **Formaciones**: al reunir un ejército en un punto que está entre sus
  unidades, las que ya están juntas allí no se mueven. Las demás van al borde
  más cercano y se paran en cuanto llegan junto a ellas, sin rodear el grupo ni
  dar pasos de más. Las marchas largas siguen como estaban. En una escena como la
  del juego original, 110 unidades quedan quietas en 7 segundos; antes, en 16.
- **Interfaz clásica**: solo cambia la pantalla de juego. Los menús, la pausa,
  las opciones y las ventanas de la partida conservan su diseño y su tamaño.
- **Zoom original (bloqueado)**: más cerca que antes. Las unidades y los
  edificios ocupan en la pantalla lo mismo que en el original a pantalla
  completa, sin estirarse.
- **Chat**: la flecha arriba va a los mensajes enviados antes y la flecha abajo a
  los más recientes. Se paran en el primero y en el último, y lo que se estaba
  escribiendo no se pierde.

## 29 de diciembre de 2026: formaciones, pesca, zoom e interfaz clásica

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Ejércitos**
- Al mandar un grupo a un punto, las unidades se juntan de verdad allí, cada una
  por su lado, sin cruzarse ni dejar un anillo alrededor de un hueco.
- La que llega cerca de su sitio y lo encuentra ocupado o cerrado se da por
  llegada: no da más pasos para colocarse ni vuelve a buscar. Cuanto más grande
  es el grupo, más margen tiene. En las pruebas, 200 unidades repartidas por el
  mapa quedan quietas en 17 segundos; antes, en 34.

**Bancos de pesca**
- Se seleccionan con un clic en cualquier parte de su dibujo, con cualquier zoom,
  también en terreno explorado que ahora está en la niebla, donde ya se veían.
- Nada los destruye: ni flechas, ni hechizos, ni explosiones, ni la tecla Supr.
  Duran toda la partida y siguen dando pescado.

**Unidades aliadas**
- Con unidades de un aliado seleccionadas, el clic derecho no hace nada: ni
  orden, ni sonido, ni marca en el suelo. Si el aliado comparte contigo el
  control de sus unidades en Diplomacia, siguen obedeciendo.

**Opciones nuevas** (Opciones, Pantalla; se conservan al cerrar el juego)
- **Zoom original de Tzar (bloqueado)**: la partida se ve al tamaño del juego
  original y ni la rueda, ni sus clics, ni el teclado lo cambian. Al quitarla
  vuelve el zoom normal.
- **Interfaz clásica de Tzar (1024x768)**: el panel y la barra de arriba de la
  partida como en el original, con sus proporciones. En pantallas
  más grandes crece todo a la vez, sin estirarse; si son más anchas, se ve más
  mapa.

**Chat**
- Con la ventana del chat abierta, **flecha abajo** vuelve a escribir el último
  mensaje enviado, para repetirlo o corregirlo.

## 29 de diciembre de 2026: once correcciones

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Clics y cursores**
- **Árboles**: con campesinos, el clic derecho vale en todo el dibujo del
  árbol, copa incluida, y un poco alrededor. Si hay varios juntos, elige el que
  está bajo el cursor. Los árboles se ven igual que antes.
- **Explorar**: el cursor de explorar se mantiene sobre el minimapa, y el clic
  da allí la orden.
- **Hechizos**: el cursor se pone rojo donde el hechizo no haría efecto: niebla,
  terreno sin explorar u objetivos que no valen. Sobre una unidad que se ve y
  que vale mantiene su color, aunque el suelo esté en la niebla. Dónde se puede
  lanzar cada hechizo no ha cambiado.

**Minimapa**
- Los puntos de una ruta con **Mayús** se ven como puntos blancos redondos, uno
  por cada punto pendiente de lo seleccionado, y se quitan al llegar.
- Las minas son cuadradas a cualquier tamaño del minimapa.

**Pociones**
- Las de los mercados asiáticos conservan sus cifras cuando están en el suelo:
  las de vida se quedaban a cero antes de recogerlas. Las cifras se ven al
  comprarlas y en el inventario.
- Las de **experiencia** suben todos los niveles que valen, con las mismas
  reglas que el combate y el mismo límite. Si la unidad no puede aprender más
  (sin Aprendizaje, Heroísmo ni academia el límite es 0), la poción no se gasta
  y el juego lo dice. Al señalar el retrato de una unidad propia se ve su
  experiencia y la que necesita.

**Torres**
- Mientras se mejoran no atacan. Al terminar, o si se cancela, vuelven a
  atacar solas.

**Movimiento**
- **Grandes ejércitos**: quien no cabe en el punto señalado busca sitio
  alrededor y se queda quieto; ya no anda sin parar.
- **Puentes de piedra**: si se cruza en los dos sentidos, cada uno va por su
  derecha. Las máquinas de asedio ya no se atascan de frente.

**Niebla**
- Las unidades enemigas ya no asoman un instante en el borde de la niebla. El
  juego las comparaba con una niebla de hasta un cuarto de segundo antes.

## 28 de diciembre de 2026: minimapa, ataque por tipo, obras, final y campesinos

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Minimapa**
- Ya no se para cuando se ve el mapa entero: con las unidades quietas o en
  marcha se pone al día varias veces por segundo, y al cambiar de jugador,
  de niebla o de exploración.
- Las minas se ven algo más grandes, con borde negro: las de oro en dorado
  vivo y las de piedra en gris claro.

**Selección**
- **Ctrl + clic** en un campesino selecciona a los de la pantalla que hacen su
  mismo trabajo. Los vaqueros ya no se mezclan con los que recogen comida.

**Ataque**
- **Alt + clic derecho** en un enemigo: cada unidad va a por el más cercano de
  ese tipo, sea cual sea la unidad que ataca, y sigue con los demás. Si uno no
  se puede alcanzar busca otro, y cuando no queda ninguno ataca a la unidad
  enemiga más cercana.

**Edificios en construcción**
- Los propios dan visión de las casillas que ocupan, ni una más, y se pueden
  seleccionar con un clic aunque no haya nadie al lado.

**Final de la partida**
- Al ganar o perder, el juego se queda quieto aunque se oculte la ventana. Si
  los demás siguen jugando en red, la partida continúa para todos.

**Campesinos**
- Los que **exploran** van al punto señalado y recorren lo que hay alrededor,
  de cerca a lejos. Después pasan a la zona sin explorar más cercana.
- Los **vaqueros** sin leche que ordeñar esperan junto a la última vaca que
  ordeñaron, o junto a la que se les mandó, y la siguen si se mueve.

## 28 de diciembre de 2026: ejércitos seleccionados sin tirones

*La red no cambia: se puede jugar con quien tenga la versión anterior.*

- Tener un gran ejército seleccionado (doble clic con ALT, un recuadro, un
  grupo) ya casi no cuesta más que tener una sola unidad. Antes, el panel de
  órdenes repasaba a todas las unidades por cada botón, dos veces en cada
  imagen, y cada marca blanca eran ocho dibujos sueltos.
- Se seleccionan las mismas unidades que antes, con los mismos botones y las
  mismas marcas.

## 28 de diciembre de 2026: ventanas nuevas y mirada del espectador

*La red no cambia: se puede jugar con quien tenga la versión anterior.*

**Ventanas de la partida**
- **Rendirse**, **Salir**, **Has ganado**, **Has sido derrotado**,
  **Diplomacia**, **Tributos** y **Mensaje** llevan los dibujos de Tzar
  Definitive Edition. Hacen lo mismo que antes.
- Los textos los escribe el juego en cada idioma. Los dibujos van en
  `Interfaz DE/ventanas`; sin esa carpeta salen las ventanas originales.
- Al ganar, la ventana ofrece **CARGAR PARTIDA**, como en el diseño.

**Espectadores (TCP/IP)**
- El espectador elige, jugador por jugador, si lo mira con su **niebla** y con
  su **exploración**. La elección se conserva durante toda la partida.
- La lista enseña el color y la civilización de cada jugador, y tacha a quien
  ha perdido.
- Solo cambia la pantalla del espectador: no se envía nada a los demás.

## 28 de diciembre de 2026: movimiento, invocaciones, niebla y repeticiones

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.
Las repeticiones y las partidas guardadas anteriores siguen con las reglas con
las que se jugaron.*

**Movimiento**
- Las unidades buscan el camino entero hasta su destino y lo siguen con menos
  giros. Rodean árboles, edificios y a otras unidades, y cruzan los bosques
  por donde caben.
- Un grupo reparte los sitios antes de salir. Dos unidades que se estorban se
  cambian el sitio, y las paradas dejan pasar a las suyas.
- La que deja de avanzar busca otro camino, y si no lo hay se para junto al
  destino. La velocidad es la de siempre.

**Invocaciones**
- El golem, el dragón, el genio y la alfombra cuestan ahora su **oro** además
  del maná, y ocupan su sitio en la población, como dicen los datos del juego.
- El oro se cobra cuando sale la criatura: parar o perder al mago no cuesta
  nada. Cada invocación trae una sola.

**Niebla**
- Las unidades enemigas ocultas ya no asoman un instante, ni se ven las que
  mueren en la niebla. Tampoco sus proyectiles, impactos, incendios, rayos y
  luces, ni los escombros que nadie ha visto.

**Repeticiones**
- El panel lateral tiene un botón por jugador, con el soldado de su
  civilización y su color, los de atrás, pausa y adelante, y dos parejas de
  gemas para **explorar** y para la **niebla**. El selector de arriba sigue.

**Castillo**
- El **campesino** tarda 8 segundos reales. Los demás tiempos no cambian.

## 28 de diciembre de 2026: segunda fase

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.*

**Hechizos**
- Las unidades no mágicas que han aprendido hechizos tienen su **libro**: la
  tecla **L** lo abre, y cada hechizo tiene dentro su propia tecla. La **Y** no
  cambia, y los magos y sacerdotes siguen con sus menús de siempre.
- Con **varios magos** seleccionados lanzan todos los que pueden: cada uno con
  su maná, su alcance y sus conocimientos. Antes solo lanzaba el primero.

**Taberna y castillos**
- Con un préstamo pendiente, el botón pasa a ser **Devolver préstamo**, con lo
  que se debe. No se puede pedir otro hasta pagarlo.
- El número de unidades dentro de castillos y puestos de guardia lleva el
  **icono original** (`INSIDE.BMP`), en el mapa y en el panel.

**Estadísticas**
- La corona del Tzar marca al **MVP**: el mejor en economía y guerra, que puede
  no ser el ganador. Cómo se calcula está en `docs/estadisticas.md`.

**Espectadores (solo TCP/IP)**
- Se puede **observar** una partida, desde el principio o ya empezada, sin
  ocupar un puesto. Caben 8, y el anfitrión puede no admitirlos.
- El espectador ve el mapa entero y elige de qué jugador ver los recursos. No
  puede dar órdenes, hablar ni parar la partida: el servidor lo descarta.
- Las partidas de la **red local, Hamachi y Radmin VPN** salen solas en la
  lista, sin escribir la dirección.

## 28 de diciembre de 2026: 34 correcciones

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.*

**Unidades**
- El **ninja** hace su animación de apuñalar al asesinar, y el **espía** la de
  atacar cuando se infiltra.
- Con varias unidades seleccionadas, el clic en otra hace que la **persigan**
  aunque se mueva.
- Las unidades no mágicas que han **aprendido hechizos** pueden lanzarlos.
- El **Rayo Incendiario** se lanza a cualquier punto del mapa a su alcance. Ya no
  sirve para entrenar con los muñecos: se entrena con el clic derecho.
- Los **vaqueros** ordeñan solo vacas de su reino, pasean cerca cuando no hay
  trabajo y enseñan el icono de la leche al ordeñar.
- Los **bancos de peces** no se agotan y el barco lleva el icono del pescado.
- Se puede talar cualquier **árbol**, y su cuadro de selección es de una casilla.

**Edificios**
- Construir **cultivos** ya no hace ruido, y al colocar un edificio no sale la
  cuadrícula.
- Los **estandartes** llevan siempre el color del dueño, y un castillo ya no
  tapa los suyos cuando se mueve o aparece algo cerca.
- Lo que se construye en la **niebla** no da visión hasta que lo descubres.
- Las **torres** sin terminar no atacan.
- **Cancelar** unidades en cola las quita de verdad y devuelve su coste.
- Los edificios enemigos se pueden **capturar** mientras se construyen, con el
  cursor de captura.
- Las **puertas** de madera y piedra se giran con Ctrl y se invierten con Alt.
- Sobre castillos y puestos de guardia se ve **cuántas unidades** hay dentro.

**Controles y mapa**
- **Ctrl + Enter** envía una alerta a los aliados en un punto del mapa.
- Una tecla cambiada para un edificio sirve también para seleccionarlo con Ctrl.
- **Tab** marca en verde la unidad activa.
- El doble clic coge las unidades equivalentes de las tres civilizaciones, y
  Ctrl + doble clic, a los campesinos del mismo oficio.
- **Ctrl + Alt + Ñ** deja puestas las banderas de vida; con Mayúsculas, solo el
  nivel.
- Los clics rápidos seleccionan siempre donde se pulsó.
- Las **minas** se ven en el minimapa: doradas las de oro y grises las de piedra.

**Aliados y ordenador**
- Con unidades compartidas, los edificios del aliado muestran sus propias
  investigaciones, y al construir se ve el edificio en verde.
- Un rival del ordenador ya no comparte unidades si rechaza la diplomacia.

**Demos e historial**
- Guardar la última demo funciona y nunca sobrescribe otra.
- Las demos se pueden mover **atrás y adelante**, con una barra de tiempo.
- **Historial** de partidas multijugador con resultados, estadísticas y demo.

*La alerta suena con `Sonidos/CHAT LOCATION.WAV`, al lado del programa.*

## 27 de diciembre de 2026: minas agotadas y música

- **Minas agotadas**: una mina de oro o de piedra que se queda sin nada enseña ya
  el hoyo vacío del original. Antes seguía dibujada como si estuviera llena,
  aunque ya no se podía trabajar en ella.
- **Música**: suenan las grabaciones de la carpeta `Musica`, que va al lado del
  programa, en lugar de las canciones MIDI: en las partidas, todas en orden
  aleatorio; en los menús, la primera o `Menu.ogg` si la hay. Las historias de los
  mapas que traen música propia la conservan.

*La música nueva necesita la carpeta `Musica`; sin ella suena la de siempre.*

## 27 de diciembre de 2026: las ventanas de la partida

- **Opciones**, al abrirlas desde el menú de la partida: diseño nuevo, con los
  apartados en una columna con iconos y la partida a la vista alrededor.
- **Estadísticas**, al terminar una partida: diseño nuevo, con los datos de la
  partida arriba, el color de cada reino, una corona para quien gana y una barra
  bajo cada número para comparar de un vistazo.
- **Guardar partida** y **Cargar partida**, desde el menú de la partida: el mismo
  diseño.
- Las cuatro son ventanas más pequeñas que la pantalla y **se arrastran con el
  ratón** desde cualquier parte libre, también desde el título.
- El menú de la partida ya no tiene el botón de **Instrucciones**.
- Con Menús > Originales, o sin la carpeta `Interfaz DE`, salen las de antes. Las
  opciones del menú principal no cambian.

## 27 de diciembre de 2026: velocidad, banderines, cruzada, botones y chat

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.*

- **Velocidad**: todo el juego va al ritmo del original, un 20 % más despacio que
  antes en todas las velocidades. En Normal, un campesino tarda 10 segundos. Las
  partidas guardadas y las repeticiones siguen valiendo.
- **Tiempo de la partida**: el reloj (F4), la duración de las estadísticas, del
  ranking y de las repeticiones y el límite de tiempo de la partida cuentan tiempo
  real, el de un reloj, a cualquier velocidad. Las pausas no cuentan.
- **Banderines**: el del punto de reunión de un edificio y los de las rutas se ven
  también donde no está explorado con la opción «Niebla suave», que los tapaba.
- **Árboles transparentes** (tecla º): solo mientras se mantiene pulsada. Con
  Ctrl y la tecla se quedan así, y otra vez Ctrl y la tecla los devuelve.
- **Cruzada**: el estandarte se pone a dos casillas de la catedral como mucho;
  más lejos sale en rojo y no se puede poner. El botón enseña cuántos cruzados
  vendrían, y está en gris mientras dura una cruzada. Vale igual para el
  ordenador.
- **Botones**: los que no se pueden usar salen en gris, con su dibujo, y el borde
  del que se pulsa se pone rojo mientras se mantiene, con el ratón o con su tecla.
- **Chat**: lo que se escribe para los aliados lo leen solo los aliados, y lo de los
  enemigos, solo los enemigos; antes lo leían todos. El servidor ya no se lo manda
  a nadie más, y quien lo lee ve para quién era.

## 27 de diciembre de 2026: nombres de las catapultas y lista de héroes

- **Balista y catapulta**: en español tenían los nombres cambiados. Ahora cada
  una lleva el suyo en las tres civilizaciones: en la unidad, en el botón del
  taller y en la ayuda. Sus costes, su fuerza y el límite de dos no cambian.
- **Lista de héroes**: al pasar el ratón por el icono de un héroe se ven su
  imagen, su vida y sus estadísticas, aunque no haya nada seleccionado.
- **Seleccionar todos los héroes**: con el último botón de la lista, o pulsando
  H dos veces.

## 27 de diciembre de 2026: la clasificatoria

*Necesita el servidor ONLINE de esta versión. Se puede jugar con las versiones
anteriores, pero la partida solo cuenta si todos tienen esta.*

- **RANKING**, en VARIOS JUGADORES, con dos listas: **1 vs 1** y **En equipo**.
- **Puntos ELO**: se empieza con 1200, y ganar a alguien más fuerte da más
  puntos. En equipo cuenta la media de cada bando.
- **Ficha de jugador**: al hacer clic en un nombre salen su puesto, sus puntos,
  partidas ganadas y perdidas con cada civilización, lo que hace por minuto y
  sus últimas partidas. El botón TU FICHA abre la tuya.
- La sala dice si la partida cuenta y, si no, por qué. Al terminar, la pantalla
  de estadísticas dice los puntos ganados o perdidos.
- Cuentan las partidas ONLINE en mapa aleatorio, sin ordenadores ni trucos, de
  uno contra uno o de equipos iguales, que duren al menos dos minutos.
- No hay que registrarse: el juego crea solo una clave para cada jugador.
- El servidor guarda la clasificatoria en la carpeta `datos`. Todo está
  explicado en [docs/servidor-online.md](docs/servidor-online.md).

## 27 de diciembre de 2026: el rival aprende de ti

- **En un jugador, la IA te imita**: copia el orden en que construyes e
  investigas, los soldados que prefieres, cómo repartes a los aldeanos y cuándo
  y con cuántos atacas. Lo hace durante la partida, con algo de retraso, y
  recuerda tus 8 últimas partidas para las siguientes.
- Se apaga en Opciones > Juego > «El rival aprende de ti». Para que olvide todo,
  borra `aprendizaje.json`.
- No cambia nada en red, en las campañas ni en un rival al que le elijas un
  comportamiento concreto.
- La guía está en [docs/ia-aprende.md](docs/ia-aprende.md).

## 27 de diciembre de 2026: menús «Tzar Definitive Edition HD»

*Los menús nuevos usan la carpeta `Interfaz DE`, que va al lado del programa.
Sin ella, el juego sale con los menús originales.*

- **Menús nuevos a 1920 × 1080**: menú principal, un jugador, campañas, elección
  de mapa, ajustes de la partida, multijugador, sala, mapa y reglas, cargar
  partida, opciones, créditos y salir. Los textos los escribe el juego, en el
  idioma elegido, y las listas, el chat y las opciones funcionan como antes.
- **Cargar partida** también está en el menú principal.
- **Otras resoluciones**: la pantalla se escala sin deformarse. Si la ventana no
  es 16:9, el fondo llega hasta los bordes y los botones siguen en su sitio.
- **Intro nueva** después de los vídeos, con entrada y salida suaves. Se salta
  con cualquier tecla o con un clic.
- **Pantallas de carga nuevas**, con una barra que avanza con la carga real y un
  consejo.
- **Los menús originales siguen ahí**: Opciones > Pantalla > Menús > Originales.
- La interfaz durante la partida es la misma de siempre. En chino se usan los
  menús originales.
- **Icono nuevo**: la corona con el logo, en el ejecutable de Windows y en la
  ventana. En Linux, al abrir el juego se añade ReTzar a las aplicaciones con su
  icono, y el archivo del programa también lo muestra.
- La guía está en [docs/menus-hd.md](docs/menus-hd.md).

## 27 de diciembre de 2026: el modo ONLINE

*Se puede jugar por TCP/IP con la versión del 25 de diciembre, pero lo de volver
a la partida solo funciona si todos, y el servidor, tienen esta.*

### Jugar sin direcciones IP
- VARIOS JUGADORES pregunta cómo quieres jugar: **ONLINE** o **TCP/IP**. TCP/IP
  es lo que había y sigue igual.
- ONLINE: lista de partidas que se actualiza sola, crear una partida pública o
  privada, elegir cuántos jugadores caben y entrar con un código de invitación.
- Necesita un servidor propio, con dos programas nuevos: `retzar-lobby`
  (partidas y salas) y `retzar-relay` (transporte). Se montan con Docker; la
  guía es [docs/servidor-online.md](docs/servidor-online.md).

### Cortes y partidas distintas, en los dos modos
- Quien pierde la conexión vuelve solo a la partida, y los demás le esperan un
  minuto. Si se cierra el juego, está el botón VOLVER A LA PARTIDA.
- Si el anfitrión se va de una partida empezada, los demás siguen.
- Si un ordenador deja de ver la misma partida que los demás, se corrige con la
  de otro jugador y se sigue jugando.
- La ventana ya no se queda parada mientras busca el servidor.

### Arreglos
- Guardar una partida con más de 50 objetos seleccionados, o con muchos avisos
  de varios reinos, hacía un archivo que luego no se podía cargar.

## 25 de diciembre de 2026: versión 1.13b, terrenos y sonidos del chat

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión, y
también el archivo nuevo `ReTzar-extra.dat`.*

### La sala
- Ya no se cierra ni saca a nadie por estar unos minutos sin hacer nada: sigue
  abierta mientras el anfitrión esté en ella.
- Todos entran con la bombilla en rojo, también el anfitrión, y JUGAR no se
  puede pulsar hasta que todas están en verde.
- DETALLES está encima de los parámetros y JUGAR, abajo a la izquierda. Ya no
  sale el texto «Faltan jugadores por estar listos».
- Los nombres admiten todos los caracteres del código ASCII, como ø, §, « o ±,
  también con Alt y el número.

### Los parámetros de la partida
- **1.11 o 1.13b**: dos botones en PARTIDA eligen con qué versión se juega. La
  1.13b cambia precios, tiempos, vida, ataque y hechizos.
- **Detalles predefinidos** en las reglas de MISIÓN EXISTENTE: deja las reglas
  como son normalmente.
- Siete terrenos nuevos para los mapas aleatorios: Otoño, Costas del mal, Valle
  desértico, Pradera (nueva), Meseta, Invierno (nuevo) y Tierras baldías.

### El chat
- Sonidos con `/` y un número, del `/3` al `/59`, en la sala y en la partida.

## 25 de diciembre de 2026: la sala del multijugador

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.*

### La sala
- Es como la del juego original: una fila por jugador con su luz de listo,
  color, nombre, civilización y equipo; el chat con los nombres en rojo y su
  barra; y a la derecha, todos los parámetros de la partida.
- Cada jugador elige su color, civilización, equipo y puesto, y pulsa ESTOY
  LISTO. La partida no empieza hasta que lo están todos.
- El anfitrión decide en cada puesto si puede entrar un jugador, juega el
  ordenador o no juega nadie.

### Los parámetros de la partida
- Una pantalla nueva, DETALLES, con todo lo del mapa aleatorio, la lista de
  mapas y misiones (también los tuyos) y las reglas, cada una explicada.
- **Máximo 2 catapultas**: en verde, dos por jugador; en rojo, sin límite.
- **Magia**: en rojo no hay torre mágica ni magos.
- También se puede elegir compartir recursos, contar las torres en la
  población, el asistente IA y la rendición de la IA.
- La siguiente sala que creas empieza con los últimos parámetros aceptados.

## 25 de diciembre de 2026: criaturas de los magos y hechizos

*Para jugar en red, todos los jugadores y el servidor necesitan esta versión.*

- Los magos ya pueden invocar golems, dragones, genios y alfombras. Se quedan
  quietos y rojos mientras reúnen el maná, y al terminar lo tienen a 0.
- Con varios magos seleccionados, cada uno invoca su criatura.
- Las unidades convertidas en piedra se ven de gris oscuro, y las que sufren
  desconcierto, rojas.
- La torre árabe enseña el icono del mago árabe.
- Los hechizos tienen su puntero al elegir dónde lanzarlos, también desde el
  inventario: uno general, otro para el desconcierto y otro para la lluvia de
  fuego. Las pociones tienen el suyo.
- El botón de la cruzada selecciona hasta 250 cruzados, no 50.

## 25 de diciembre de 2026: sacerdotes, hielo, maná y muñecos

### Unidades y magia
- Con varios sacerdotes seleccionados, todos curan y todos bendicen, no solo
  uno.
- Las unidades congeladas se ven azules, como de hielo, hasta que se les pasa.
- Los héroes de las tabernas salen con la vida que les toca por su nivel si se
  conoce la Preparación física. Lo mismo las unidades que salen con nivel
  gracias a la Fama.
- Las unidades que se quedan sin muñeco de entrenamiento, o sin sitio a su
  alrededor, siguen en otro cercano mientras puedan subir de nivel.
- Los muñecos de entrenamiento y los campos de cultivo ya no arden.

### Panel y cursores
- Los magos y sacerdotes tienen una barra azul de maná debajo de la de vida, y
  el icono de maná enseña solo el que les queda.
- La parte perdida de la barra de vida es roja, en unidades y edificios.
- Las carretas de comerciantes enseñan siempre el oro que llevan.
- El cursor es una X dorada al elegir los mercados de una carreta.

## 25 de diciembre de 2026: selección, catapultas y trucos

- Se pueden seleccionar hasta 250 unidades a la vez (antes 50), y cada grupo
  guarda otras tantas.
- Cada jugador puede tener dos catapultas a la vez, de cualquiera de los tres
  tipos. La siguiente espera al 100% en su taller hasta que se pierde una. Las
  campañas y las lecciones no tienen este límite.
- Trucos escritos en el chat, todos en `trucos.md`. En red solo funcionan
  cuando todos los jugadores han escrito `hmprettypleasewithsugarontop`.
- Las águilas y gaviotas vuelan por su cuenta.

## 24 y 25 de diciembre de 2026: arreglos tras jugar con un amigo

### Partida
- La pausa para todo: nadie puede dar órdenes mientras dura, y cualquier
  jugador puede quitarla.
- Rendirse, con confirmación. Entre dos jugadores gana el otro y se ve el mapa
  entero; con más, quien se rinde puede seguir mirando y usar el chat hasta
  pulsar Desconectar.
- El segundo jugador ya oye los sonidos y lee los avisos de su reino.
- Los ajustes se guardan aunque la carpeta del juego esté protegida.
- Arreglado el bloqueo del ordenador al ir a colocar una granja. La causa exacta
  no se pudo demostrar, pero la cuadrícula se dibuja ahora de otra forma y no ha
  vuelto a pasar en las pruebas.
- Registro `retzar.log` para investigar fallos, y vigilancia de la memoria en
  Linux.

### Campesinos y vacas
- El título del campesino es su oficio: Leñador, Minero, Vaquero, Recolector…
- La vaca muestra su comida y su leche, y al morir deja jamones separados que se
  pueden seleccionar para ver cuánta comida llevan.
- Cada vaca la ordeña un solo campesino, y los vaqueros buscan solos otra vaca o
  recogen primero los jamones.
- Los vaqueros ya no se quedan atascados.
- Tras construir un almacén, una serrería o una granja, los campesinos se ponen
  a trabajar solos a los 10 segundos.
- El árbol elegido para talar queda marcado.
- Cursor de reparar sobre los edificios dañados.

### Edificios, exploración y mapa
- Mientras un edificio investiga, no crea unidades y se ocultan las demás
  tecnologías.
- Los restos de los edificios se quedan en el suelo hasta que se construye
  encima.
- El fuego de los edificios es más fluido.
- Explorar lleva a cada unidad a zonas sin descubrir y tiene su propio cursor.
- Con Mayús, cada clic de una ruta deja un banderín.

### Cruzada e inventario
- El estandarte de la cruzada enseña cuántos cruzados quedan y tiene un botón
  para seleccionarlos a todos.
- El inventario muestra el icono y la cantidad de cada objeto.

## 24 de diciembre de 2026: controles

- Zoom con la rueda del ratón, de 0,5 a 2 aumentos.
- Teclas de órdenes, edificios, unidades y tecnologías que se pueden cambiar en
  Opciones.
- Las teclas de los submenús de construcción funcionan sin abrirlos.
- La tecla Pausa funciona también en red.
- El botón de campesinos parados se apaga cuando no hay ninguno.
- La mano cancela una obra o una investigación y devuelve su coste.
- Órdenes de movimiento hacia zonas sin explorar y con el clic derecho en el
  minimapa.
- El clic derecho sobre una unidad del propio grupo ya funciona, y el recuadro de
  los árboles está en su sitio.
- Pegar texto con Ctrl+V.

## 23 de diciembre de 2026: repeticiones

- Las partidas en mapas aleatorios y en red se graban solas al terminar, en
  `Demos/tzar.wdm`, y se pueden guardar con otro nombre.
- Al verlas se puede cambiar la velocidad, mostrar el mapa entero y elegir el
  jugador cuya vista se sigue.

## 22 de diciembre de 2026: campañas, estadísticas y muertos

- Campañas propias en carpetas, y una nueva: *El clan TH*, de seis misiones.
- Página de estadísticas al terminar: militar, economía y resumen.
- Los muertos conservan el color de su reino.

## 21 y 22 de diciembre de 2026: editor de mapas

- Editor dentro del juego, con su propia pantalla: terreno, árboles, recursos,
  unidades y edificios, en mapas nuevos o ya hechos.
- Ventana de reglas, eventos y acciones para crear misiones.
- Duplicar, girar, seleccionar con un recuadro y cambiar las propiedades de cada
  objeto.
- Los bordes entre terrenos ya no dejan cuadros marcados.

## 21 de diciembre de 2026: multijugador

- Partidas en red con salas, contraseñas y chat, y un servidor propio que
  también se puede abrir desde el juego.
- Linux y Windows juegan juntos.
- Si las partidas de dos jugadores dejan de coincidir, el juego lo detecta y
  avisa.
- Mapas propios en la carpeta `Maps`.
- Textos nuevos traducidos a los idiomas del juego.

## 21 de diciembre de 2026: versión portátil

- El juego funciona sin tener instalado el Tzar original: todo va en
  `ReTzar.dat`.
- Versiones para Windows y para Linux, esta también en sistemas menos recientes.

## 21 de diciembre de 2026: los comienzos

- Catálogo de los gráficos y sonidos originales, y un programa para convertirlos.
- Primer prototipo en Godot, con vista isométrica, dos civilizaciones,
  movimiento y combate.
- Decisión de seguir sobre ReTzar, que ya tenía casi todo el juego, con su vista
  original. El prototipo de Godot quedó en pausa.
