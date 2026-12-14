cls
set JAVA_HOME=C:\Users\hinst\.jdks\temurin-25.0.3
CALL mvn clean package -DskipTests
%JAVA_HOME%\bin\java -Dserver.port=8081 -XX:+UseCompactObjectHeaders -XX:+UseSerialGC -jar target\web-counter-0.0.1-SNAPSHOT.jar
