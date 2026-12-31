# Novedades

## 0.3.5 (31 December 2026)

Biblion ya es software libre, bajo la GNU GPL 3.0 o posterior.

### New

- **Efectos en tres niveles.** *Ajustes → Apariencia → Efectos* elige cuánto se mueve Biblion: *Ninguno*, todo quieto y lo más ligero; *Sutiles*, entradas suaves y portadas que se elevan; o *Completos*, donde las portadas se inclinan un poco hacia ti con un reflejo de luz, el progreso brilla y la tarjeta grande del Inicio tiene motas de luz y una lámpara cálida que sigue al ratón. Si tenías apagadas las animaciones, Biblion empieza en *Ninguno*. La opción del sistema de reducir el movimiento se respeta siempre.
- **Un Inicio nuevo.** La tarjeta grande es un cielo de noche, dice la serie del libro y a su lado muestra tu lectura de esta semana día a día, con tu racha; en ventanas estrechas pasa debajo del libro. Las filas del Inicio se inclinan y brillan como la biblioteca, y la fecha va junto al saludo.
- **Seguir leyendo en el menú.** El libro que lees está arriba del menú, con su progreso, y se abre donde lo dejaste.
- **Elegir libros, rehecho.** Pulsa *Seleccionar* y una barra ocupa el lugar del título con el número de elegidos y todas las acciones. Las marcas van en la esquina de cada portada, arrastrar un recuadro elige las portadas que toca, Espacio elige y Supr manda a la papelera, siempre preguntando antes. Una búsqueda nueva empieza de cero, así nunca se toca nada oculto.
- **Colecciones en la ficha del libro.** Solo salen las colecciones en las que está el libro, cada una con su ×; *Añadir a colección* abre una lista pequeña con buscador, casillas, cuántos libros tiene cada una y la forma de crear una nueva. *Por leer* es un marcapáginas junto al corazón.

### Changed

- Los grupos del menú se pliegan cada uno por su cuenta y se quedan como los dejas, sin líneas de rama.
- El botón de buscar salió del menú: Ctrl+K abre la búsqueda.

### Fixed

- **Lectura en voz alta en Linux.** Las frases ya leídas se quedaban marcadas en la página; ahora solo se marca la que se lee.
- La última página termina un libro o tomo en todos los modos: la última doble página, una última página corta en modo tira y la última pantalla.
- Los audiolibros ya no se montan unos sobre otros en las filas del Inicio.

## 0.3.4 (26 December 2026)

### New

- **Siguiente capítulo o tomo en el lector.** Al terminar un cómic, manga o manhwa que forma parte de una serie, también en PDF, el siguiente aparece en una esquina; pasa la página una vez más, o pulsa *Continuar*, y se abre sin salir del lector. Retroceder desde la primera página ofrece el anterior. Los libros de texto se leen hasta el final sin esto; un PDF cuenta como dibujado por sus temas (Manga, Manhwa, Cómics…), su carpeta o los otros tomos de su serie.
- **Quién es el autor.** La página de un autor puede mostrar su foto y una biografía breve de Wikipedia, con sus años y dónde nació. Está apagado hasta que lo actives, solo se envía el nombre del autor y lo encontrado se queda en tu equipo. Si Biblion elige a la persona equivocada, *No es este autor* lo oculta y *Buscar de nuevo* lo recupera. Los mangakas que Wikipedia no conoce se buscan en AniList.

- **Imágenes de cerca.** Una imagen de un libro se abre sola con doble clic, o con un clic en el centro de la página, y se amplía con la rueda o los botones. En un PDF, un doble clic donde la página no tiene texto abre la página entera en grande.
- **Ajustes para un libro.** *Solo para este libro*, en los ajustes de lectura, deja que un libro tenga su propia letra, espaciado y colores mientras los demás conservan los suyos.
- **Pasar solo.** El botón de reproducir, o la P, pasa las páginas cada pocos segundos, o baja despacio un libro en modo continuo, a la velocidad que elijas. Se para al final del libro.
- **Guía de lectura.** Una franja sigue la línea que lees y el resto se oscurece; cae siempre sobre líneas enteras y se mueve con el puntero o con las flechas arriba y abajo. En los ajustes de lectura, en *Luz*, y en los ajustes de vista de un PDF. En una página escaneada, que no tiene texto, la franja sigue al puntero libremente y las flechas la mueven la altura de una línea.
- **Lo que trae una versión nueva.** Cuando Biblion encuentra una versión nueva, muestra lo que trae junto a *Actualizar ahora*, y *Ajustes* queda marcado en el menú hasta que la instalas. Después de actualizar, una ventana cuenta una vez lo nuevo. Los cambios de todas las versiones están en *Ajustes → Acerca de*.

### Changed

- Ajustes, Descargas y las fuentes de manga aprovechan toda la ventana, en pantallas grandes y pequeñas.
- Sin barras de desplazamiento: todo se desplaza igual que antes, sin ellas.

### Fixed

- **Pasar páginas en un libro.** Las páginas pasadas rápido se podían perder mientras cargaba el capítulo siguiente, y el número de debajo contaba letras, así que saltaba de varias en varias o se quedaba igual. Ahora cada pulsación es una pantalla, cuentan todas las pulsaciones rápidas y dice en qué página del capítulo estás.

## 0.3.3 (24 December 2026)

### Fixed

- **Manga en Windows.** El motor de manga se detenía nada más arrancar en Windows, porque Biblion le daba su carpeta escrita de una forma que Java no lee. Ahora arranca.
- Si el motor de manga se detiene al arrancar, Biblion dice por qué, lo intenta otra vez y, si sus archivos están dañados, lo descarga de nuevo solo.
- Los detalles de internet aplicados a toda una serie solo completaban lo que le faltaba a cada tomo, así que un autor sacado mal de los nombres de archivo se quedaba. Ahora lo que marques llega a todos los tomos; cada uno conserva su título y su portada.

## 0.3.1 (22 December 2026)

Esta versión permite que Biblion se actualice solo a partir de ahora, y lo hace más seguro.

### New

- **Actualizaciones desde Biblion.** *Ajustes → Acerca de* busca una versión nueva cuando lo pides y la instala con un clic, sin volver a descargar Biblion: el AppImage y Windows se sustituyen solos y se abren de nuevo, y los paquetes `.deb` y `.rpm` piden tu contraseña para instalarla. Cada actualización debe llevar la firma de Biblion, o no se instala, y antes se hace una copia de seguridad. Para que te avise al abrirse, activa *Buscar versiones nuevas al abrir Biblion*; está apagado hasta que lo enciendas. Las copias de la 0.3.0 y anteriores tienen que instalar esta versión a mano una vez.

### Fixed

- Enviar a la papelera un libro de un disco desconectado lo quitaba de Biblion con sus notas y su progreso. Ahora se queda, y Biblion pide conectar el disco.

### Privacy

- Las contraseñas de tus catálogos se guardan en un archivo de ajustes que solo tu usuario puede leer.
- Las bibliotecas de código con las que se hace Biblion están al día, con sus arreglos de seguridad, y cada cambio se prueba en GitHub antes de publicarse.
- El motor de manga recibe una contraseña nueva cada vez que arranca, así que ningún otro programa de tu ordenador puede usarlo. Biblion también te explica qué son las extensiones antes de que añadas una lista de ellas.
- Biblion te abre carpetas, nunca otros archivos, así que no se puede usar para arrancar un programa.

## 0.3.0 (18 December 2026)

Esta versión trae manga, voces naturales que te leen y las herramientas para poner en orden toda tu biblioteca.

### Library

- **Un menú más corto.** Las secciones se reúnen en Biblioteca, Mi lectura y Descubrir, que se despliegan como las ramas de un árbol y se abren donde las dejaste. Fija las que más uses con el botón derecho. Los ajustes tienen menos apartados, y la salud de la biblioteca está en Ajustes → Biblioteca.
- **Trabaja con muchos libros a la vez.** Elígelos con el botón de seleccionar, <kbd>Ctrl</kbd>+clic, <kbd>Shift</kbd>+clic para un tramo entero o <kbd>Ctrl</kbd>+<kbd>A</kbd>. Después añádelos a una colección o a favoritos, márcalos como terminados o no leídos, o envíalos a la papelera.
- **Edita muchos libros juntos**: autor, serie con sus números en orden, temas, idioma y editorial. Lo que dejes vacío se queda como estaba.
- **Cuida los archivos**: copia libros a una carpeta o a un USB, muévelos dentro de tu biblioteca o dales nombres ordenados. Ves cada cambio antes de que ocurra, nada se sobrescribe, y puedes deshacer lo movido y lo renombrado.
- **Un menú en el botón derecho** para libros, colecciones y secciones.
- **Cada pantalla tiene su propia búsqueda.** Libros, cada colección, serie y formato, autores, series, temas y notas buscan solo en lo que muestran (<kbd>Ctrl</kbd>+<kbd>F</kbd> o <kbd>/</kbd>); toda la biblioteca, con <kbd>Ctrl</kbd>+<kbd>K</kbd>. Los nombres se encuentran por cualquier parte y sin tildes: *guin* encuentra *Le Guin* y *cortazar*, *Cortázar*.
- La búsqueda de la biblioteca puede quedarse oculta hasta que la llames, en *Ajustes → Apariencia*.
- **La carpeta de Biblion.** La primera vez que se abre, Biblion pregunta dónde crear su propia carpeta, con `Books`, `Audiobooks`, `Manga` y `Data` dentro, y traslada allí sus datos. Todo lo que descarga va a ella; tus carpetas de biblioteca, estén donde estén, se quedan como están salvo que tú pidas lo contrario. Ajustes → Biblioteca → *Ubicaciones* muestra cada sitio con su ruta completa, lo abre y lo cambia tras enseñar la ruta antigua y la nueva; lo que Biblion descargó puede moverse también (con el progreso de lectura y las notas). Un disco desconectado se detecta al arrancar en lugar de empezar una biblioteca vacía.
- **Una sola lista de carpetas de biblioteca.** Las carpetas de libros y de audiolibros son ahora una sola lista; cada carpeta dice qué contiene (libros, audiolibros o ambos), y las carpetas propias de Biblion aparecen marcadas.

### Reading

- **Mucho más para ajustar mientras lees.** Los libros de texto tienen ahora un tema con tus propios colores, cualquier fuente de tu equipo, grosor, espacio entre letras, palabras y párrafos, sangría, márgenes y la línea más larga en deslizadores, calidez y brillo para la noche, páginas que se deslizan o no, y lo que muestra la barra bajo la página, reloj incluido. En el lector van en pestañas; cada deslizador se puede restablecer por separado.
- Los PDF, los cómics y los libros escaneados tienen contraste además de brillo.
- *Ajustes → Lectura* tiene una pestaña para cada tipo de libro, junto a una página que muestra lo que cambias mientras lo cambias.
- **Gestos de touchpad y ratón**: ve atrás y adelante con dos dedos o con los botones laterales, y pasa las páginas de un libro o pellizca para cambiar su tamaño. *Ajustes → Touchpad y ratón* tiene una zona para probarlos y te deja cambiar o apagar cada uno.

### Read aloud

- **Lectura en voz alta.** Pulsa los auriculares mientras lees un libro de texto (<kbd>L</kbd>) y una voz natural te lo lee, marca cada frase y pasa las páginas. La voz se crea en tu ordenador, así que tus libros nunca se envían a ninguna parte, y las voces solo se descargan cuando lo pides.
- Tres modelos de voz para elegir, cada uno con su claridad, velocidad y memoria a la vista: *Supertonic 3* (rápido, 31 idiomas), *Kokoro* (español e inglés) y *Pocket TTS* (español, inglés, alemán, italiano y portugués). Cada libro lo lee uno que habla su idioma.
- Elige la voz, su velocidad, la pausa entre párrafos y el idioma de cada libro. El estilo *Misterio* es grave y pausado, con eco, y va bien con el nuevo ambiente *Lugar abandonado*.
- Selecciona un texto y elige *Escuchar* para empezar ahí. El ambiente baja mientras habla la voz.

### Discover

- **Manga.** Una pantalla nueva, *Manga*, busca manga, manhwa y cómics a la vez en todas las fuentes que elijas, empezando por lo popular. Abre una serie para ver su historia y sus capítulos, y descarga uno, varios (Mayús+clic marca un tramo) o todos: cada capítulo se convierte en un archivo de cómic en tu carpeta de manga, con una carpeta por serie, y se lee en la biblioteca como cualquier cómic. Añades una lista de extensiones por su dirección y eliges fuentes por idioma; las de adultos quedan ocultas salvo que un interruptor en Ajustes las muestre. Al activarlo se descarga una vez el motor que hace el trabajo (Suwayomi, con su propio Java); después arranca cuando hace falta y descansa solo, únicamente en tu ordenador. Apagado hasta que lo actives.
- **Cada fuente de manga por separado.** Abre una fuente para ver lo popular o lo nuevo, buscar en ella y usar sus propios filtros: géneros que pedir o dejar fuera, tipos, orden, estado. La búsqueda en todas las fuentes puede limitarse a los idiomas que elijas.
- **Libros gratis y audiolibros gratis**, cada uno en su propia pantalla. Una vez activados, se abren con los más populares y puedes filtrarlos por tema e idioma, y ordenarlos.
- **Catálogos.** Añade el catálogo OPDS de un servidor que uses, como Calibre-Web, Komga, Kavita o Suwayomi, con su acceso si lo pide. Recorre sus estanterías, busca en él y añade sus libros a tu biblioteca; van a *Descargas* como lo demás. Biblion no trae ningún catálogo, y están apagados hasta que los actives.
- **Descargas.** Libros gratis, audiolibros, diccionarios y voces comparten ahora una pantalla, donde puedes pausarlos, seguir o cancelar. Si se corta la conexión, siguen solos; si cierras Biblion, siguen al abrirlo. Nada empieza de cero, salvo que el sitio no lo permita.
- **Una carpeta para cada servicio de descarga.** Antes de la primera descarga de Project Gutenberg, LibriVox o un catálogo, Biblion pregunta dónde guardarla y recomienda una carpeta (la de las descargas anteriores, si las hay). Dentro, pone nombre a todo por autor y título. *Ajustes → Biblioteca* las muestra y permite cambiarlas; lo descargado antes se queda donde está.

### Ambience

- **Un ambiente nuevo.** Guitarra, piano, arpa, chelo y una guitarra eléctrica suave, todos grabados, tocan piezas que Biblion compone sobre la marcha, cada una con su tonalidad, sus acordes y su melodía. Elige quién toca, cuánta energía y lo grande que es la sala, o pide otra pieza.
- El ambiente tiene un panel nuevo: escenas con su propia luz, sonidos en fichas que se llenan según su volumen y *Sorpréndeme*, que crea una mezcla al azar.
- Sonidos nuevos: pájaros, arroyo, campanillas de viento, gato ronroneando, tren nocturno, disco antiguo y ruido verde. Van y vienen un poco, como afuera. Escenas nuevas: *Sendero del bosque*, *Tren nocturno*, *Sofá y gato* y *Templo tranquilo*.
- Biblion lee ahora tu música por sí misma, así que MP3, M4A, FLAC, OGG y WAV suenan sin instalar nada. Las canciones se mezclan entre sí, puedes moverte por ellas y pueden turnarse con los instrumentos.

### Stats

- **Estadísticas de lectura renovadas.** Mira una semana, un mes o un año. Hoy tiene su propio anillo y su racha, el mes es un calendario que se entiende y el año muestra doce meses pequeños que se abren con un clic.
- **Más metas**: minutos al día y páginas a la semana, además de libros al año.
- **Corregir el tiempo de lectura**: un libro que se quedó abierto toda la noche, o un tiempo contado dos veces, se puede cambiar o quitar día a día. Biblion pregunta antes de guardar.

### And also

- Audiolibros: elige cuánto retroceden y avanzan los botones y las flechas.
- *Ajustes → Acerca de* muestra las novedades de cada versión, cómo está hecho Biblion y cómo ayudar.
- *Ajustes → Servicios en línea* tiene un interruptor para descargar voces, apagado hasta que lo enciendas, y una lista de todo lo descargado para quitar lo que no quieras.
- Ventanas estrechas: la barra lateral se queda en iconos, y Ajustes, Catálogos y el reproductor de audiolibros se reorganizan para caber.

### Fixed

- Las descargas grandes ya no fallan tras media hora en conexiones lentas.
- El disco y la casete de un audiolibro frenan y se paran donde están, y vuelven a empezar desde ahí, en vez de saltar atrás y encogerse.

### Good to know

- En Linux ahora necesita un sistema de 2024 en adelante, como Ubuntu 24.04, Debian 13 o Fedora 40. Los anteriores pueden seguir con la 0.2.1.
- Probado en Linux. El instalador de Windows se crea automáticamente y aún no se ha probado a mano.
- Cada touchpad es distinto: si los gestos van demasiado rápidos o lentos, cámbialos en *Ajustes → Touchpad y ratón*.
- En Linux, los audiolibros M4B necesitan un decodificador AAC. Los paquetes `.deb` y `.rpm` recomiendan uno; el AppImage no lo incluye, así que puede reproducir MP3 pero no M4B.

## 0.2.1 (13 December 2026)

### New

- **Ajustes de lectura para cada tipo de libro.** Los PDF, los cómics y los libros escaneados (DjVu) tienen ahora los suyos, aparte de los de texto: fondo, brillo, ajuste, ancho de la tira y espacio entre páginas. Están en el lector y en *Ajustes → Lectura*.
- **Subrayados, notas y marcadores en PDF, cómics y libros escaneados.** Selecciona texto en un PDF para subrayarlo, o arrastra sobre cualquier página para marcar una zona, con un color y una nota. Los marcadores guardan el sitio exacto en páginas largas. Todo está en *Notas* con el resto de tu biblioteca.
- **Color de página.** El fondo ya no cambia las páginas de un PDF. Su color es ahora una opción aparte, también para cómics y libros escaneados: original, blanco, cálido, tinta o invertido.
- **Páginas del mismo ancho.** Todas las páginas de un PDF se muestran igual de anchas, sea cual sea su tamaño, y sin separación se leen como una sola página larga.

### Fixed

- Las páginas de los cómics y los libros DjVu no cargaban: todas decían que no se podían leer. Los archivos nunca estuvieron dañados.
- Los PDF y cómics largos ocupaban gigas de memoria, hasta que el sistema cerraba Biblion. Ahora solo se dibuja lo que está cerca de la pantalla, con la misma calidad, y la memoria se devuelve según lees.
- Pulsar una flecha dos veces seguidas en un PDF solo pasaba una página.

## 0.2.0 (13 December 2026)

Esta versión va de cómics, diccionarios e idiomas: los cómics tienen datos de verdad, las palabras se explican en su propio idioma y Biblion habla ahora español.

### New

- **Interfaz en español.** Biblion empieza en el idioma de tu sistema, y puedes cambiarlo en *Ajustes → Apariencia*.
- **Más formatos**: FB2, TXT, DOCX, ODT, RTF, DjVu, CB7 y CBT.
- **Datos de cómics**, de la Grand Comics Database: autores, fecha, editorial y género de cada número. Los tomos de manga se encuentran por el nombre de su obra.
- **Una serie entera de una vez**: completa lo que le falta a cada libro con una sola búsqueda.
- **Datos dentro de tus cómics**, para que otros programas los lean. Los CBZ se actualizan en el sitio; un CBR pasa a CBZ con las mismas páginas, y tú eliges si se borra el original.
- **Diccionarios para descargar**, de Wiktionary y FreeDict. Muchos explican un idioma en ese mismo idioma, y encuentran una palabra por sus otras formas: «dijeron» lleva a *decir*, «went» a *go*.
- **Libros y audiolibros gratis** de Project Gutenberg y LibriVox.
- **Los audiolibros lucen como tales**: como un CD, una casete o una portada clásica. Ahora tienen su propio sitio, aparte de los libros.

### Better

- Los ajustes están reorganizados, con su propio buscador y un aspecto nuevo.
- Los archivos con varios capítulos, como «Serie - 01-10.pdf», se reconocen como serie.
- Si una fuente no sabe quién hizo un número, Biblion propone los autores de los números de alrededor, cuando coinciden.

### Fixed

- Abrir un libro con doble clic no funcionaba en ventanas estrechas.
- Una página de cómic que fallaba una vez se quedaba en blanco hasta cerrar el cómic. Ahora se vuelve a pedir, y hay un botón para intentarlo a mano.
- Tras elegir un resultado en *Buscar datos en internet*, Escape actuaba sobre la biblioteca de detrás de la ventana.

### Privacy

Todo lo que usa internet sigue apagado hasta que lo enciendas en *Ajustes → Privacidad y conexión*, y solo envía lo que buscas. Sin cuenta y sin datos de uso.

### Good to know

- Tu biblioteca se actualiza la primera vez que abres esta versión. Tus archivos no cambian.
- La Grand Comics Database responde 30 búsquedas por hora, así que una serie larga se completa en varias tandas.
- Esta versión se ha probado en Linux. El instalador de Windows se crea automáticamente y aún no se ha probado a mano: si algo falla, por favor [abre una incidencia](https://github.com/3Vynia/Biblion/issues).
- En Linux, los audiolibros M4B necesitan un decodificador AAC. Los paquetes `.deb` y `.rpm` lo recomiendan; la AppImage no lo incluye, así que puede reproducir MP3 pero no M4B.

## 0.1.1 (13 December 2026)

Biblion puede reproducir ya tus audiolibros, y se arreglan dos problemas de la primera versión.

### New

- **Audiolibros**: elige su carpeta en *Ajustes → Biblioteca*. Un archivo M4B es un libro, y también una carpeta de MP3. El reproductor tiene capítulos, velocidad, temporizador para dormir y marcadores, recuerda dónde ibas y sigue en una barra pequeña mientras navegas.
- **La búsqueda perdona erratas**: propone la palabra correcta, o la usa cuando no encuentra nada más.
- **Licencias** de todo lo que usa Biblion, en *Ajustes → Acerca de*.

### Fixed

- Tu propia música no sonaba en el ambiente en Linux.
- Buscar palabras en Wiktionary estaba encendido desde el principio. Ahora está apagado hasta que lo enciendas, también si actualizas: está en *Ajustes → Privacidad y conexión*.

### Good to know

- En Linux, los audiolibros M4B necesitan un decodificador AAC. Los paquetes `.deb` y `.rpm` lo recomiendan; la AppImage no lo incluye, así que reproduce MP3 pero no M4B.
- Los audiolibros se han probado en Linux, pero aún no en Windows.

## 0.1.0 (14 November 2026)

La primera versión.
