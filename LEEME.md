# QMusic: crear el instalador en GitHub

1. Crea una cuenta en github.com y un repositorio nuevo, marcado como **Private**.
2. Descomprime el ZIP y abre la carpeta QMusic.
3. En el repositorio elige "uploading an existing file" y arrastra TODO lo que hay dentro de QMusic (no la carpeta QMusic en sí). Pulsa "Commit changes".
4. Comprueba que aparezca la carpeta .github. Si falta: "Add file > Create new file", nombre `.github/workflows/instalador.yml`, y pega el contenido de ese archivo.
5. Pestaña Actions > "Crear instalador" > "Run workflow". Espera a que salga la marca verde.
6. Abre esa ejecución y, abajo en "Artifacts", descarga QMusic-instalador.
7. Descomprime, haz doble clic en el .exe e instala. Copia ese mismo .exe a tu otra PC.

Si las descargas dejan de funcionar, vuelve a ejecutar el paso 5 e instala la versión nueva.
Si algo sale en rojo, abre el paso que falló y copia el mensaje.
