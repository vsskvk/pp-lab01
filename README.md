# Лабораторная работа № 1. Модель памяти и атомарные операции

Решение на Rust (edition 2024, Rust 1.85+). В библиотеке реализованы
атомарный счётчик на `fetch_add` и CAS, тест буфера записи с порядками
`relaxed` и `seqcst`, а также кольцевая очередь SPSC.

## Сборка и тесты

```sh
cargo build --release
cargo test --release
```

## Команды harness

```text
info
counter <T> <N> <relaxed|seqcst> [--cas]
litmus <N> <relaxed|seqcst>
spsc <capacity> <items>
bench-counter <T> <N> <relaxed|seqcst>
bench-spsc <capacity> <items>
```

Локальный запуск:

```sh
./target/release/harness info
```

Сборка и запуск в Docker:

```sh
docker build -t pp-lab .
docker run --rm pp-lab info
```
