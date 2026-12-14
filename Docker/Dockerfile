# Stage 1: build the jar with Maven inside Docker.
# Runs on the build machine's native architecture ($BUILDPLATFORM) since the
# jar is platform-independent; only the runtime stage below targets arm64.
FROM --platform=$BUILDPLATFORM maven:3.9-eclipse-temurin-25-noble AS build
WORKDIR /build
COPY pom.xml .
RUN --mount=type=cache,target=/root/.m2 mvn -B --no-transfer-progress dependency:go-offline
COPY src ./src
RUN --mount=type=cache,target=/root/.m2 mvn -B --no-transfer-progress package

# Stage 2: runtime image (linux/arm64 for the Orange Pi)
FROM eclipse-temurin:25.0.3_9-jdk-noble
RUN mkdir /app
RUN mkdir /app/data
WORKDIR /app
COPY --from=build /build/target/web-counter-0.0.1-SNAPSHOT.jar app.jar
RUN chown -R 1000:1000 /app
USER 1000:1000
EXPOSE 8080
ENTRYPOINT ["java", "-Xmx100m", "-XX:+UseCompactObjectHeaders", "-XX:+UseSerialGC", "-jar", "app.jar"]
