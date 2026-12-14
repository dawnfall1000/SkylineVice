@echo off
set PATH=G:\tools\ninja;G:\tools\winlibs\mingw64\bin;G:\tools\llvm\bin;C:\Program Files\Git\cmd;C:\Program Files\Git\usr\bin;C:\Users\n1ght\AppData\Local\Programs\Python\Python312;C:\WINDOWS\system32;C:\WINDOWS;C:\WINDOWS\System32\WindowsPowerShell\v1.0
set SSL_CERT_FILE=C:\Program Files\Git\mingw64\etc\ssl\certs\ca-bundle.crt
if exist "C:\Program Files\Git\ucrt64\etc\ssl\certs\ca-bundle.crt" set SSL_CERT_FILE=C:\Program Files\Git\ucrt64\etc\ssl\certs\ca-bundle.crt
cd /d G:\ak
if not exist build\build.ninja cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF -DCMAKE_C_COMPILER=gcc -DCMAKE_CXX_COMPILER=g++ -DPython3_EXECUTABLE=C:/Users/n1ght/AppData/Local/Programs/Python/Python312/python.exe -DANYPS5_KYTY_JOBS=%NUMBER_OF_PROCESSORS% || exit /b 1
cmake --build build --target kyty_gpu libs relinker --parallel %NUMBER_OF_PROCESSORS% || exit /b 2
for %%f in (libgcc_s_seh-1.dll libstdc++-6.dll libwinpthread-1.dll) do copy /y G:\tools\winlibs\mingw64\bin\%%f build\core\libs\libs\ >nul
echo BUILD OK
