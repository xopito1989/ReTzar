# Controles añadidos por ReTzar

Los controles del juego original siguen igual. Esta versión añade:

- **Zoom**: la rueda acerca y aleja en cinco pasos; un clic con la rueda
  vuelve al tamaño original. Con la opción **Zoom original de Tzar
  (bloqueado)** la partida se queda al tamaño del juego original y nada de esto
  lo cambia.
- **Interfaz clásica de Tzar (1024x768)**: en Opciones, Pantalla. Pone el panel,
  y la barra de recursos del original, con sus proporciones, a la izquierda, a
  la derecha o abajo según la opción del panel. Los menús y las ventanas no cambian.
- **Clic derecho en el minimapa**: las unidades seleccionadas van a ese punto.
- **Clic derecho sobre una de las unidades seleccionadas**: ella se para y
  las demás van hasta ella.
- **Rutas con Mayús**: con Mayús pulsada, cada clic derecho deja un banderín
  en el mapa, hasta que se suelta la tecla y la ruta empieza.
  En el minimapa, los puntos pendientes se ven como puntos blancos.
- **Pausa** (tecla Pausa): para la partida y la reanuda, también en red.
  Mientras dura, nadie puede mover, construir, investigar ni usar ningún
  botón; siguen funcionando la vista, la selección, el chat y el menú de la
  partida. En red, cualquier jugador puede reanudarla.
- **Rendirse**: en el menú de la partida, tras pedir confirmación, da la
  partida por perdida y se deja de controlar las unidades. Entre dos jugadores
  gana el otro y se ve el mapa entero, sin niebla. Con más jugadores se puede
  seguir mirando y usar el chat, hasta pulsar **Desconectar** en ese mismo
  menú: entonces sale el mapa entero y la ventana de derrota, con la
  repetición y las estadísticas.
- **Explorar**: la unidad va al punto señalado y descubre lo que hay a su
  alrededor, de lo más cercano a lo más lejano. Cuando esa zona está vista pasa
  a la más cercana con terreno sin explorar y la recorre igual. Varias se
  reparten el terreno. Se para cuando no queda nada a su alcance, y cualquier
  otra orden la detiene.
- **Atacar a un tipo** (Alt + clic derecho en un enemigo): cada unidad
  seleccionada, sea la que sea, va a por el enemigo de ese tipo que tenga más
  cerca, y sigue con los demás del mismo tipo. Si no queda ninguno, ataca a la
  unidad enemiga más cercana. Sin Alt se ataca solo al señalado, como siempre.
- **Edificios en construcción**: se seleccionan con un clic, como los terminados,
  y siempre se ven las casillas que ocupan, aunque no haya nadie al lado.
- **La mano**: en un edificio en construcción lo cancela y devuelve lo que
  corresponda; en uno que investiga o mejora algo, para ese trabajo y
  devuelve su coste. Mientras trabaja, el edificio no crea unidades, y sus
  botones y los de las demás tecnologías no se muestran.
- **Campesinos y vacas**: el título del campesino es su oficio de ese momento
  (Leñador, Minero, Vaquero, Recolector…), o Campesino si no hace nada. La
  vaca muestra la comida que dará, de 300 a 600, y su leche; al morir deja los
  jamones en casillas distintas a su alrededor. Con un clic en un jamón se ve
  cuánta comida lleva.
- **Vaqueros**: cada vaca la ordeña un solo campesino; los demás buscan otra
  que tenga 50 de leche. Mientras la ordeñan, la vaca no se mueve: si se le manda
  ir a un sitio, va cuando terminan o cuando el campesino se marcha. Con el clic derecho en una vaca se la ordeña aunque
  tenga menos; al terminar, el campesino sigue con las que estén llenas. Si la
  vaca muere, primero recogen todos los jamones, poniéndose encima de cada uno, y
  luego van a otra vaca. Mientras no hay ninguna con leche esperan junto a la
  última que ordeñaron, o junto a la que se les mandó si aún no han ordeñado,
  con paseos cortos y descansos; si la vaca se va, van con ella. Solo ordeñan vacas de su reino. Con leche en las manos
  nunca esperan: antes la llevan a la granja.
  Una vaca suprimida mientras la ordeñan muere cuando el campesino termina.
- **Trabajo automático**: los campesinos que terminan un almacén, una serrería
  o una granja y pasan 10 segundos sin órdenes se ponen a trabajar solos de
  mineros, leñadores o vaqueros, si hay mina, árboles o vacas cerca. Los que
  terminan cualquier otro edificio buscan una tarea cercana a los 2 minutos.
  Cualquier orden, también la de parar, cancela la espera.
- **Objetos**: con el botón derecho pulsado, arrastra un objeto del inventario al
  suelo o sobre otra unidad, propia o aliada, que pueda llevarlo. En cada casilla
  cabe uno; si está ocupada, va a la libre más cercana.
- **Alertas**: un aro rojo en el minimapa marca dónde te atacan.
- **Reparar**: con campesinos seleccionados, el clic derecho en un edificio
  dañado siempre lo repara, aunque vayan cargados.
- **Restos**: los de un edificio destruido o suprimido se quedan en el suelo
  hasta que se construye encima.
- **Talar**: con un campesino, el clic derecho en cualquier punto de la casilla
  del árbol manda talarlo; no hace falta acertar en el dibujo.
- **Órdenes bloqueadas**: si una unidad no avanza nada en unos cinco segundos,
  deja la orden y se para. Quien hace cola o da un rodeo sigue.
- **Árboles transparentes** (tecla º en el teclado español): mientras se mantiene
  pulsada. Con Ctrl y la tecla se quedan así hasta que se repite.
- **Punto de reunión**: con un edificio que crea unidades seleccionado, el clic
  derecho pone su banderín, que se ve también en lo que no está explorado.
- **Botones**: los que no se pueden usar están en gris; el que se pulsa, con el
  ratón o con su tecla, tiene el borde rojo mientras se mantiene.
- **Chat**: con los botones de su ventana se escribe a todos, solo a los aliados,
  solo a los enemigos o a los jugadores que se marquen. Nadie más lo recibe.
  Las flechas arriba y abajo recorren los mensajes enviados, para repetirlos o
  corregirlos.
- **Bancos de pesca**: se seleccionan con un clic en cualquier parte de su
  dibujo. No se pueden destruir ni se agotan.
- **Unidades aliadas**: se pueden seleccionar para verlas, pero el clic derecho
  no les da órdenes, salvo que el aliado comparta su control en Diplomacia.
- **Alerta en el mapa** (Ctrl + Enter): señala a tus aliados, con un sonido, el
  punto del mapa donde está el ratón. Se ve en el mapa y en el minimapa.
- **Seguir a una unidad**: con varias unidades seleccionadas, el clic derecho en
  otra hace que la sigan mientras se mueve, hasta que muere o dejan de verla.
- **Vista de las banderas de vida** (Ctrl + Alt + Ñ): deja puestas o quita las de
  aliados y enemigos. Con Mayúsculas además, se ve solo el nivel de las
  unidades.
- **Selección por tipo**: el doble clic coge también las unidades equivalentes de
  las otras dos civilizaciones, si son de tu reino. Ctrl + clic en un campesino
  selecciona a los de la pantalla que hacen el mismo trabajo: madera, oro,
  piedra, comida de los campos, vacas, construir… Los vaqueros y los que
  recogen comida son dos trabajos distintos.
- **Tab**: con varios tipos seleccionados, la unidad cuyos botones se ven tiene un
  marco verde.
- **Puertas**: antes de colocarlas, Ctrl las gira y Alt invierte el lado al que se
  abren.
- **Puentes**: antes de colocarlos, Ctrl los gira.
- **Seguir con la cámara** (Espacio): mientras se mantiene pulsado, la cámara
  sigue a lo seleccionado; con varias unidades, al centro del grupo.
- **Guarnición**: sobre los castillos y puestos de guardia se ve cuántas unidades
  tienes dentro.
- **Torres**: no atacan hasta estar terminadas.
- **Rayo Incendiario**: se puede lanzar a cualquier punto del mapa a su alcance,
  también sin una unidad. No sirve para entrenar con los muñecos.
- **Cruzada**: el botón de la catedral enseña cuántos cruzados vendrían. El
  estandarte se pone a dos casillas de ella como mucho; más lejos sale en rojo.
  Al convocarla aparece su estandarte. Con un clic en él se ve
  cuántos cruzados quedan, y su botón los selecciona a todos.
- **Inventario**: cada objeto muestra su cantidad; los iguales van juntos, y
  los libros enseñan los usos que les quedan.
- **Selección**: se pueden seleccionar hasta 250 unidades a la vez, y cada grupo
  guarda otras tantas.
- **Curar y bendecir**: con varios sacerdotes seleccionados, la orden vale para
  todos: cada uno cura o bendice con su propio maná, y el que no tiene
  bastante para curar espera a recuperarlo.
- **Maná**: los magos y sacerdotes tienen una barra azul debajo de la de vida, y
  el icono de maná enseña el que les queda. En un grupo, la barra es la de
  todos juntos.
- **Vida**: la parte perdida de la barra se ve en rojo, en unidades y edificios.
- **Hechizos en las unidades**: las congeladas se ven azules, como de hielo; las
  convertidas en piedra, de gris oscuro; y las que sufren desconcierto, rojas,
  hasta que se les pasa.
- **Golems, dragones, genios y alfombras**: cuestan más maná del que tiene un
  mago (600, 800, 300 y 500). El mago se queda quieto y rojo mientras lo reúne,
  2 puntos por segundo, o más con Concentración; al salir la criatura, su maná
  queda a 0. Con varios magos seleccionados, cada uno invoca la suya. Otra
  orden lo interrumpe.
- **Libro de hechizos**: las unidades no mágicas que han aprendido hechizos lo
  abren con **L**. Dentro, cada hechizo tiene su propia tecla, la que sale entre
  paréntesis; los que no puedes pagar salen en gris con el maná que falta. Con
  varias unidades salen los hechizos que alguna conoce y los lanzan las que
  pueden. Los magos y los sacerdotes tienen sus menús de siempre. La L se puede
  cambiar en Opciones, como las demás.
- **Varios magos**: un hechizo lo lanzan todos los seleccionados que lo conocen,
  tienen maná y llegan al objetivo. Los demás siguen con lo suyo.
- **Préstamo de la taberna**: con uno pendiente, su botón pasa a ser **Devolver
  préstamo**. Está en gris mientras no tengas bastante para pagarlo.
- **Punteros de hechizos y libros**: una mano para los hechizos, otra con
  destellos para el desconcierto y llamas para la lluvia de fuego. Las
  pociones tienen el suyo.
- **Carretas de comerciantes**: con un clic en una se ve siempre el oro que
  lleva, aunque sea 0. Al elegir los mercados de su ruta, el cursor es una X
  dorada.
- **Muñecos de entrenamiento**: quien se queda sin sitio o sin muñeco sigue con
  el más cercano que tenga sitio, tuyo o de un aliado, a 20 casillas como
  mucho, mientras pueda subir de nivel. Ni los muñecos ni los campos arden.
- **Tabernas**: los héroes y las unidades que salen con nivel por la Fama
  tienen la vida de ese nivel si tu reino conoce la Preparación física.
- **Catapultas**: cada jugador, también el ordenador, puede tener dos a la vez,
  de cualquiera de los tres tipos. La siguiente se queda al 100% en su taller
  hasta que se pierde una. Las misiones de campaña y las lecciones no tienen
  este límite.
- **Héroes** (tecla H, sin nada seleccionado): al pasar el ratón por el icono de
  un héroe se ven su imagen, su vida y sus estadísticas, como si estuviera
  seleccionado. El último botón de la lista los selecciona a todos, y pulsar H
  otra vez hace lo mismo: con H dos veces tienes a todos tus héroes.
- **Trucos**: se escriben en el chat; están todos en `trucos.md`.
- **Atajos de construcción**: la tecla de cualquier edificio funciona desde
  Construir y desde cualquiera de sus categorías. Se abre sola la categoría del
  edificio, con el campesino aún seleccionado y el edificio listo para colocarlo.
- **Panel de mando**: en Opciones se elige a la derecha, a la izquierda o
  **abajo**, los tres sitios del juego original.
- **F12**: quita la piedra de los paneles y deja el mapa en toda la pantalla,
  con los botones, el minimapa, los recursos y la población en su sitio. Otra vez
  F12 la devuelve.
- **Avisos**: abajo a la izquierda se lee lo que pasa en tu reino, con los textos
  originales: «Unidad creada», «Edificio construido»… Con Inicio, RePág y
  AvPág se repasan los sucesos y se vuelve a leer cada uno.
- **Ctrl + clic derecho** en una poción o un libro del suelo: la unidad se queda
  en la casilla de al lado y lo usa desde ahí, sin pisarlo.

## Cambiar las teclas

Opciones → **Teclas** tiene seis apartados: mapa, partida, órdenes,
edificios, unidades y tecnologías. Haz clic en una orden y pulsa la tecla
nueva. Si otra orden del mismo menú ya la usaba, se queda sin tecla: una
tecla nunca hace dos cosas. **Predeterminado** las devuelve todas,
después de preguntarlo.

Quedan fijas las cifras (grupos), Ctrl con una letra (ir a los edificios),
F11 (captura) y F12 (paneles sin fondo).
