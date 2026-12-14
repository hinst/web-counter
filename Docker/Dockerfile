# The jar file should be ready before building this Docker image
FROM eclipse-temurin:25.0.3_9-jdk-noble
RUN mkdir /app
RUN mkdir /app/data
WORKDIR /app
COPY target/web-counter-0.0.1-SNAPSHOT.jar app.jar
RUN chown -R 1000:1000 /app
USER 1000:1000
EXPOSE 8080
ENTRYPOINT ["java", "-Xmx100m", "-XX:+UseCompactObjectHeaders", "-XX:+UseSerialGC", "-jar", "app.jar"]