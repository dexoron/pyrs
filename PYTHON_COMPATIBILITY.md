<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Python 3.14.11 и py.rs

Карта возможностей для **py.rs 3.14.11-pr.1** по состоянию на [ревизию c8c12b4](https://github.com/dexoron/pyrs/tree/c8c12b485a50d8267e5d3e71229a7204dca74274). Эталон — CPython 3.14.11 из [upstream.toml](upstream.toml). [План развития](ROADMAP.md)

**Как читать карту**

| Статус | Значение |
|---|---|
| ✅ Работает | Реализован указанный сценарий. Соседние операции и граничные случаи оцениваются отдельно. |
| 🟡 Частично | Работает часть вариантов. В строке указаны доступные операции или ограничения. |
| ⬜ Нет | Возможность пока недоступна для исполнения. |
| ❔ Не проверено | Нужна отдельная проверка поведения или платформы. |

В чекбоксах галочка означает, что работает именно названная операция. Пустой чекбокс с пометкой **Частично** означает неполную поддержку. Разбор синтаксиса в AST сам по себе не даёт галочку. Для каждого раздела указан уровень детализации. Например, для библиотеки перечислены модули, а для C API — группы интерфейсов.

## Результаты проверок

| Набор | VM | Adaptive | Cranelift |
|---|---:|---:|---:|
| [semantics-v1](tests/compatibility.py) | 23/30 | 23/30 | 23/30 |
| [Дифференциальные проверки](tests/differential.py) | 167/167 | 167/167 | 167/167 |
| [Сгенерированные циклы](tests/loop_oracle.py) | 49/49 | 49/49 | 49/49 |
| [Числовые массивы pyrs](tests/arrays.py) | 8/8 | 8/8 | Не входит в набор |

Проверено на Linux x86-64 в отладочной сборке с Cranelift. **76,67%** — доля совпадений на 30 фиксированных программах. Сравнение учитывает stdout, код выхода и класс ошибки. Семь расхождений в этом наборе связаны с замыканиями, `statistics`, классами, дескрипторами, включениями списков, генераторами и async. Результаты остальных наборов учитываются отдельно. [Методика измерения скорости](benchmark/README.md)

## Навигация

[Синтаксис](#синтаксис) · [Типы и операции](#типы-и-операции) · [Управление и функции](#управление-и-функции) · [Объекты](#объекты) · [Исключения](#исключения) · [Импорт](#импорт) · [Встроенные функции](#встроенные-функции) · [Стандартная библиотека](#стандартная-библиотека) · [CLI](#cli) · [C API и ABI](#c-api-и-abi) · [Экосистема](#экосистема)

## Синтаксис

Основа — [справочник языка](https://docs.python.org/3.14/reference/index.html), [грамматика](https://docs.python.org/3.14/reference/grammar.html) и [изменения Python 3.14](https://docs.python.org/3.14/whatsnew/3.14.html). Реализация проходит через [адаптер Ruff](crates/pyrs-parser/src/lib.rs) и [компилятор](crates/pyrs-compiler/src/lib.rs).

- [x] Пустой файл, комментарии, пробелы, отступы, вложенные блоки и несколько инструкций на строке.
- [x] Имена, присваивания, вызовы и группировка выражений скобками.
- [x] Литералы `True`, `False`, `None`, целых, float, строк, списков, кортежей, словарей и множеств.
- [x] Двоичная, восьмеричная, десятичная и шестнадцатеричная запись целых, разделители цифр и экспоненциальная запись float.
- [x] Одинарные, двойные и тройные кавычки, экранирование, сырые строки и склейка строковых литералов.
- [ ] **Частично** Кодировки исходника. CLI читает UTF-8. Автоматический выбор кодировки по объявлению в файле отсутствует.
- [ ] **Частично** Диагностика синтаксиса. Ошибки разбора выводятся до исполнения. Полное совпадение текстов, позиций и предупреждений с CPython не проверено.
- [ ] **Частично** Строки документации. Строковый литерал допустим, метаданные `__doc__` отсутствуют.
- [ ] **Частично** Аннотации переменных, параметров и результата. Простые формы разбираются. Доступ к отложенным аннотациям отсутствует.
- [ ] Литералы байтов, комплексных чисел и `...`.
- [ ] Форматированные f-строки и шаблонные t-строки, вложенные спецификации и преобразования.
- [ ] Оператор присваивания `:=`, звёздочные выражения и распаковка `**` в словаре.
- [ ] Псевдонимы типов через `type`, параметры типов, ограничения, значения по умолчанию и обобщённые определения.
- [ ] Директивы `from __future__ import …`.
- [ ] Протоколы интерактивного разбора и интерактивное продолжение многострочных выражений.
- [ ] **Не проверено** Полное покрытие идентификаторов Unicode, нормализации, переносов строк и всех ошибок грамматики.

## Типы и операции

[Встроенные типы Python](https://docs.python.org/3.14/library/stdtypes.html) · [Значения VM](crates/pyrs-vm/src/lib.rs) · [Числовые операции](crates/pyrs-vm/src/numeric.rs) · [Индексация и итерация](crates/pyrs-vm/src/sequence.rs)

### Числа и логика

- [x] `None`, `bool`, `int` и `float` как значения. Проверка истинности поддерживаемых значений.
- [x] Целые произвольной точности с переходом от i64 к BigInt при переполнении.
- [x] Сложение, вычитание, умножение, обычное деление, деление нацело и остаток для целых и float.
- [x] Знак остатка при отрицательном делителе, сравнение больших целых с float и обработка деления на ноль.
- [x] Целочисленные `&`, `|`, `^`, `~`, `<<`, `>>` и унарные `+`, `-`.
- [x] `and`, `or`, `not`, короткое замыкание и возврат значения операнда.
- [x] Цепочки сравнений и условное выражение `a if test else b`.
- [ ] **Частично** Степени. Поддерживаются неотрицательные целые показатели и часть операций float. Отрицательная степень целого и комплексный результат отсутствуют.
- [ ] **Частично** Числа с плавающей точкой. Есть обычная арифметика, NaN, бесконечности и знаковый ноль. Полное совпадение округления, преобразований и вывода не проверено.
- [ ] **Частично** `==`, `!=`, `<`, `<=`, `>`, `>=`. Числа поддерживаются, для строк и коллекций реализована часть сравнений.
- [ ] **Частично** `is`, `is not`. Работают для `None`, bool, ряда объектов и общих ссылок. Общей модели идентичности чисел и строк нет.
- [ ] **Частично** `in`, `not in`. Работают для строк, списков, кортежей, словарей и множеств. Нет общего протокола поиска.
- [ ] **Частично** `+=`, `-=`, `*=`, `/=`, `//=`, `%=`, `**=`, побитовые присваивания и сдвиги. Работают для поддерживаемых операций с именем или индексом. Изменение коллекций на месте реализовано не полностью.
- [ ] Матричное умножение `@`, `@=` и перегрузка операторов.
- [ ] Комплексная арифметика, `real`, `imag`, `conjugate` и `from_number`.
- [ ] Методы `int` и `float` — `bit_length`, `bit_count`, `to_bytes`, `from_bytes`, `as_integer_ratio`, `is_integer`, `hex`, `fromhex`, `from_number`.
- [ ] Согласование пределов CPython. В py.rs действуют собственные ограничения для степеней, сдвигов, повторений и размеров коллекций.

### Строки и двоичные данные

- [x] Unicode, `len`, обход по символам, `ord`, индексация и срезы с шагом.
- [x] Конкатенация и повторение строк. Поиск подстроки через `in`.
- [ ] **Частично** `str.replace` с двумя строками. Аргумент ограничения числа замен отсутствует.
- [ ] Методы регистра и проверки символов — `capitalize`, `casefold`, `lower`, `upper`, `title`, `swapcase`, `isalnum`, `isalpha`, `isascii`, `isdecimal`, `isdigit`, `isidentifier`, `islower`, `isnumeric`, `isprintable`, `isspace`, `istitle`, `isupper`.
- [ ] Поиск и разбиение — `count`, `find`, `rfind`, `index`, `rindex`, `startswith`, `endswith`, `split`, `rsplit`, `splitlines`, `partition`, `rpartition`, `join`.
- [ ] Обработка границ — `strip`, `lstrip`, `rstrip`, `removeprefix`, `removesuffix`, `center`, `ljust`, `rjust`, `zfill`, `expandtabs`.
- [ ] `encode`, `translate`, `maketrans`, `format`, `format_map` и форматирование через `%`.
- [ ] `bytes`, `bytearray`, их методы, `decode`, `hex`, `fromhex` и двоичное форматирование.
- [ ] `memoryview`, буферный протокол, многомерные представления, `cast`, `release` и режим только для чтения.

### Коллекции

- [x] Литералы списков, кортежей, словарей и множеств. Вложенные списки и словари, общие ссылки и рекурсивный вывод.
- [x] Чтение по индексу, отрицательные индексы, срезы списка и кортежа. Запись по индексу и срезу списка.
- [x] Повторение списков, `append`, копирование срезом и общие ссылки на вложенные объекты.
- [x] Порядок вставки словаря, обновление существующего ключа, `get`, `keys`, `items`, `values` и обход.
- [x] Скаляры в множествах, `add`, проверка принадлежности и уникальности.
- [x] Сравнение вложенных списков, словарей, кортежей и множеств на равенство.
- [ ] **Частично** Ключи словаря и элементы множества. Доступны строки, числа, bool и `None`. Нет ключей NaN, хешируемых кортежей и пользовательских объектов.
- [ ] **Частично** `range` с одним, двумя или тремя целыми аргументами и шагом обоих знаков. Аргументы ограничены i64. Индексация, срезы, `len`, `start`, `stop`, `step`, `count` и `index` отсутствуют.
- [ ] **Частично** Множества обходятся в порядке вставки. Набор методов и порядок выдачи отличаются от CPython.
- [ ] Конкатенация списков и кортежей, повторение кортежей, лексикографическое сравнение и удаление элементов.
- [ ] Методы списков и кортежей — `count`, `index`, `extend`, `insert`, `pop`, `remove`, `clear`, `copy`, `reverse`, `sort`.
- [ ] Методы словарей — `fromkeys`, `copy`, `clear`, `pop`, `popitem`, `setdefault`, `update`. Объединение через `|`, `|=` и операции над представлениями.
- [ ] `frozenset`, операции объединения, пересечения, разности и симметрической разности. Проверки подмножеств и надмножеств.
- [ ] Методы множеств — `isdisjoint`, `issubset`, `issuperset`, `union`, `intersection`, `difference`, `symmetric_difference`, `copy`, `update`, `intersection_update`, `difference_update`, `symmetric_difference_update`, `remove`, `discard`, `pop`, `clear`.

## Управление и функции

[Простые инструкции](https://docs.python.org/3.14/reference/simple_stmts.html) · [Составные инструкции](https://docs.python.org/3.14/reference/compound_stmts.html) · [Модель исполнения](https://docs.python.org/3.14/reference/executionmodel.html)

- [x] `pass`, выражения, присваивания, цепочки присваиваний и распаковка фиксированного размера.
- [x] `if`, `elif`, `else`, `while`, `for`, `break`, `continue`, `else` у циклов и вложенные циклы.
- [x] `def`, `return`, неявный возврат `None`, вызовы, рекурсия и передача функций как значений.
- [x] Позиционные и именованные аргументы пользовательских функций, значения по умолчанию и `*args`.
- [x] Локальные слоты, чтение глобальных имён и `UnboundLocalError` при чтении незаданной локальной переменной.
- [x] `iter`, `next`, значение по умолчанию для `next`, разделяемая позиция итератора и `StopIteration`.
- [ ] **Частично** Вложенные определения функций. Есть создание функций, отсутствует захват переменных внешнего кадра.
- [ ] **Частично** Пространства имён. Локальные имена определяются по присваиваниям. Полноценная таблица символов, `global`, `nonlocal` и ячейки замыканий отсутствуют.
- [ ] **Частично** Итерация. Есть встроенные итераторы, нет пользовательских `__iter__`, `__next__`, `__reversed__` и `__length_hint__`.
- [ ] `del`, `assert`, распаковка `a, *rest = seq`, присваивание атрибутам и удаление имён.
- [ ] `lambda`, замыкания, декораторы, параметры только по позиции или только по имени, `**kwargs`, вызовы с `*args` и `**kwargs`.
- [ ] `match/case`, шаблоны, захват имён, альтернативы и guards.
- [ ] `with`, несколько менеджеров контекста и протокол `__enter__` / `__exit__`.
- [ ] Включения списков, словарей и множеств, фильтры, вложенные включения и генераторные выражения.
- [ ] `yield`, `yield from`, `send`, `throw`, `close` и делегирование генератору.
- [ ] `async def`, `await`, `async for`, `async with`, асинхронные включения, генераторы и корутины.

## Объекты

[Модель данных Python](https://docs.python.org/3.14/reference/datamodel.html) · [Владение и сборка циклов в py.rs](docs/adr/0007-objects-ru.md)

- [x] Общие ссылки на изменяемые коллекции, проверка их идентичности и освобождение недостижимых циклов.
- [ ] **Частично** Встроенные операции сопоставлены с вариантами Value. Пользовательская диспетчеризация специальных методов отсутствует.
- [ ] **Частично** Объекты функций и исключений существуют в VM. Общий доступ к их атрибутам и метаданным отсутствует.
- [ ] Классы, экземпляры, конструкторы, `__new__`, `__init__`, `__del__`, `__slots__` и `__dict__`.
- [ ] Наследование, множественное наследование, MRO, `super`, метаклассы, `__prepare__`, `__init_subclass__` и `__mro_entries__`.
- [ ] Доступ к атрибутам, `__getattribute__`, `__getattr__`, `__setattr__`, `__delattr__`, `__dir__`, связанные методы и дескрипторы.
- [ ] `__get__`, `__set__`, `__delete__`, `__set_name__`, `property`, `classmethod` и `staticmethod`.
- [ ] Пользовательские `__call__`, `__repr__`, `__str__`, `__bytes__`, `__format__`, `__bool__`, `__hash__`, сравнения и арифметические методы, включая отражённые и изменяющие операции.
- [ ] Протоколы последовательностей, отображений, индексации, буферов, асинхронного обхода и менеджеров контекста.
- [ ] `__class_getitem__`, `__instancecheck__`, `__subclasscheck__`, `__match_args__`, обобщённые типы и абстрактные базовые классы.
- [ ] Метаданные функций, объектов кода, кадров, генераторов и корутин. Доступ к `__code__`, `__defaults__`, `__closure__`, `__annotations__` и `__annotate__`.
- [ ] Слабые ссылки, финализаторы, пользовательское управление сборкой мусора и наблюдение за объектами.

## Исключения

[Иерархия CPython](https://docs.python.org/3.14/library/exceptions.html) · [Типы ошибок VM](crates/pyrs-vm/src/fault.rs) · [Обработчики и traceback](docs/adr/0008-exceptions-ru.md)

- [x] `try`, `except`, общий обработчик, кортеж классов, привязка через `as` и очистка имени при выходе.
- [x] `else`, `finally`, повторный `raise`, `raise … from …`, `from None` и передача исключения через вызовы.
- [x] Раскрутка при `return`, `break`, `continue` и ошибках. Предупреждения о выходе из `finally`.
- [ ] **Частично** CLI выводит traceback, имена функций и позиции. Для многострочного выражения показывается первая строка. Доступ из Python к кадрам и объектам traceback отсутствует.
- [ ] **Частично** Встроенные классы принимают ноль или один аргумент. Полная модель `args`, атрибуты, `add_note`, `with_traceback`, `__context__` и `__cause__` недоступны.
- [ ] Пользовательские классы исключений, `ExceptionGroup`, `BaseExceptionGroup`, `except*` и полная система предупреждений.

### Встроенные классы исключений

Статус относится к доступности имени в программе и обработке класса. Диагностика с тем же названием сама по себе не означает, что класс доступен через `except`.

| py.rs | Группа | Имена |
|---|---|---|
| 🟡 Частично | Доступны как классы | `ArithmeticError`, `BaseException`, `Exception`, `ImportError`, `IndexError`, `KeyError`, `LookupError`, `MemoryError`, `NameError`, `OSError`, `OverflowError`, `RecursionError`, `RuntimeError`, `StopIteration`, `TypeError`, `UnboundLocalError`, `ValueError`, `ZeroDivisionError` |
| ⬜ Нет | Остальные классы | `AssertionError`, `AttributeError`, `BaseExceptionGroup`, `BufferError`, `EOFError`, `ExceptionGroup`, `FloatingPointError`, `GeneratorExit`, `IndentationError`, `KeyboardInterrupt`, `ModuleNotFoundError`, `NotImplementedError`, `PythonFinalizationError`, `ReferenceError`, `StopAsyncIteration`, `SyntaxError`, `SystemError`, `SystemExit`, `TabError`, `UnicodeDecodeError`, `UnicodeEncodeError`, `UnicodeError`, `UnicodeTranslateError` |
| ⬜ Нет | Подклассы OSError | `BlockingIOError`, `BrokenPipeError`, `ChildProcessError`, `ConnectionAbortedError`, `ConnectionError`, `ConnectionRefusedError`, `ConnectionResetError`, `FileExistsError`, `FileNotFoundError`, `InterruptedError`, `IsADirectoryError`, `NotADirectoryError`, `PermissionError`, `ProcessLookupError`, `TimeoutError` |
| ⬜ Нет | Предупреждения | `BytesWarning`, `DeprecationWarning`, `EncodingWarning`, `FutureWarning`, `ImportWarning`, `PendingDeprecationWarning`, `ResourceWarning`, `RuntimeWarning`, `SyntaxWarning`, `UnicodeWarning`, `UserWarning`, `Warning` |
| ⬜ Нет | Псевдонимы OSError и внутренний класс | `EnvironmentError`, `IOError`, `_IncompleteInputError` |

## Импорт

[Система импорта Python](https://docs.python.org/3.14/reference/import.html) · [Доступные экспорты py.rs](crates/pyrs-vm/src/modules.rs)

- [x] `import`, `import … as …`, `from … import …` и псевдонимы для встроенных модулей `math`, `json`, `re`, `pyrs`.
- [ ] **Частично** Доступ к экспортам через вызов `module.function(...)` или импорт по имени. Общее чтение атрибутов модуля и его метаданных отсутствует.
- [ ] Импорт нескольких модулей одной инструкцией, `from … import *`, `__all__` и относительные импорты.
- [ ] Поиск и исполнение файлов `.py`, пространства имён модулей, пакеты, подмодули и `__init__.py`.
- [ ] Кеш `sys.modules`, повторный импорт, циклические зависимости, повторная загрузка и откат при ошибке.
- [ ] `sys.path`, `sys.meta_path`, `path_hooks`, `importlib`, спецификации, загрузчики и пользовательские механизмы поиска.
- [ ] `__main__`, `__name__`, `__file__`, `__package__`, `__loader__`, `__spec__`, `__path__` и `__cached__`.
- [ ] Пакеты пространств имён, импорт из ZIP, скомпилированные `.pyc`, замороженные модули и динамические расширения.

## Встроенные функции

Все 71 имя из [справочника встроенных функций и типов](https://docs.python.org/3.14/library/functions.html). Вызовы перечислены отдельно от литералов и операторов. Например, `[1, 2]` и `list(...)` поддерживаются, а `tuple(...)` пока отсутствует при наличии литерала кортежа.

| Имя | py.rs | Возможность или ограничение |
|---|---|---|
| `__import__` | ⬜ Нет | Программный интерфейс импорта. |
| `abs` | ⬜ Нет | Абсолютная величина и модуль комплексного числа. |
| `aiter` | ⬜ Нет | Получение асинхронного итератора. |
| `all` | ⬜ Нет | Проверка истинности всех элементов. |
| `anext` | ⬜ Нет | Ожидание следующего элемента асинхронного итератора. |
| `any` | ⬜ Нет | Проверка истинности хотя бы одного элемента. |
| `ascii` | ⬜ Нет | Представление объекта с экранированием символов вне ASCII. |
| `bin` | ⬜ Нет | Двоичная запись целого. |
| `bool` | ⬜ Нет | Явное преобразование в логическое значение. Литералы и проверка истинности работают. |
| `breakpoint` | ⬜ Нет | Вызов отладчика. |
| `bytearray` | ⬜ Нет | Изменяемый массив байтов. |
| `bytes` | ⬜ Нет | Неизменяемая последовательность байтов. |
| `callable` | ⬜ Нет | Проверка возможности вызова. |
| `chr` | ⬜ Нет | Символ по кодовой точке. |
| `classmethod` | ⬜ Нет | Метод, получающий класс. |
| `compile` | ⬜ Нет | Компиляция исходника или AST из Python-кода. |
| `complex` | ⬜ Нет | Комплексное число. |
| `delattr` | ⬜ Нет | Удаление атрибута. |
| `dict` | 🟡 Частично | Пустой словарь. Конструктор из отображения, пар и именованных аргументов отсутствует. |
| `dir` | ⬜ Нет | Список имён и атрибутов. |
| `divmod` | ⬜ Нет | Пара из частного и остатка. |
| `enumerate` | ⬜ Нет | Обход с порядковым номером. |
| `eval` | ⬜ Нет | Вычисление выражения из строки или объекта кода. |
| `exec` | ⬜ Нет | Выполнение динамического кода. |
| `filter` | ⬜ Нет | Отбор элементов по предикату. |
| `float` | 🟡 Частично | Преобразование чисел и части строк. Нет вызова без аргументов и протокола пользовательских преобразований. |
| `format` | ⬜ Нет | Форматирование по спецификации. |
| `frozenset` | ⬜ Нет | Неизменяемое множество. |
| `getattr` | ⬜ Нет | Чтение атрибута по имени. |
| `globals` | ⬜ Нет | Глобальное пространство имён. |
| `hasattr` | ⬜ Нет | Проверка наличия атрибута. |
| `hash` | ⬜ Нет | Хеш объекта. |
| `help` | ⬜ Нет | Интерактивная справка. |
| `hex` | ⬜ Нет | Шестнадцатеричная запись целого. |
| `id` | ⬜ Нет | Идентификатор объекта. |
| `input` | ⬜ Нет | Чтение строки из стандартного ввода во время исполнения. |
| `int` | 🟡 Частично | Преобразование чисел и десятичных строк. Нет явного основания, вызова без аргументов и пользовательских преобразований. |
| `isinstance` | ⬜ Нет | Проверка типа экземпляра. |
| `issubclass` | ⬜ Нет | Проверка наследования. |
| `iter` | 🟡 Частично | Один аргумент для встроенных итерируемых объектов. Вариант с функцией и признаком остановки отсутствует. |
| `len` | 🟡 Частично | Строки, списки, кортежи, словари, представления словаря, множества и массивы pyrs. Нет длины range и пользовательских объектов. |
| `list` | 🟡 Частично | Пустой список или построение из поддерживаемого итерируемого объекта. Для ряда источников действует ограничение размера. |
| `locals` | ⬜ Нет | Текущее локальное пространство имён. |
| `map` | ⬜ Нет | Применение функции к элементам, включая strict. |
| `max` | ⬜ Нет | Максимум с необязательным ключом. |
| `memoryview` | ⬜ Нет | Представление буфера без копирования. |
| `min` | ⬜ Нет | Минимум с необязательным ключом. |
| `next` | ✅ Работает | Получение элемента встроенного итератора, вариант с запасным значением и StopIteration. |
| `object` | ⬜ Нет | Базовый объект и корень иерархии типов. |
| `oct` | ⬜ Нет | Восьмеричная запись целого. |
| `open` | ⬜ Нет | Открытие файла и настройка потока. |
| `ord` | 🟡 Частично | Кодовая точка одного символа Unicode. Байтовые аргументы недоступны. |
| `pow` | ⬜ Нет | Возведение в степень и модульный вариант. Оператор ** поддерживается отдельно. |
| `print` | 🟡 Частично | Вывод поддерживаемых значений с пробелами и переводом строки. Нет sep, end, file и flush. |
| `property` | ⬜ Нет | Управляемый атрибут. |
| `range` | 🟡 Частично | Целочисленная последовательность с одним, двумя или тремя аргументами i64. Реализован обход. |
| `repr` | ⬜ Нет | Строковое представление объекта. Внутреннее форматирование коллекций реализовано. |
| `reversed` | ⬜ Нет | Обратный итератор. |
| `round` | ⬜ Нет | Округление с заданным числом разрядов. |
| `set` | 🟡 Частично | Пустое множество или построение из поддерживаемого итерируемого объекта со скалярными элементами. |
| `setattr` | ⬜ Нет | Установка атрибута по имени. |
| `slice` | ⬜ Нет | Конструктор объекта среза. Синтаксис индексации со срезом работает. |
| `sorted` | ⬜ Нет | Сортировка с ключом и обратным порядком. |
| `staticmethod` | ⬜ Нет | Метод без автоматической привязки экземпляра. |
| `str` | ⬜ Нет | Явное преобразование в строку. Литералы, вывод и часть операций поддерживаются. |
| `sum` | ⬜ Нет | Суммирование элементов. |
| `super` | ⬜ Нет | Поиск метода по порядку наследования. |
| `tuple` | ⬜ Нет | Конструктор кортежа. Литералы кортежей работают. |
| `type` | ⬜ Нет | Интроспекция типа и динамическое создание классов. |
| `vars` | ⬜ Нет | Словарь атрибутов или локальное пространство имён. |
| `zip` | ⬜ Нет | Параллельный обход последовательностей, включая strict. |

### Константы и имена окружения

- [x] `None`, `True`, `False` как значения языка.
- [ ] `Ellipsis`, `NotImplemented`, `__debug__`, `__build_class__` и служебные атрибуты модуля `builtins`.
- [ ] Имена, добавляемые `site` — `quit`, `exit`, `copyright`, `credits`, `license`.
- [ ] `__builtins__` и доступ к изменяемому пространству встроенных имён.

## Стандартная библиотека

В каталоге перечислены **297** имён верхнего уровня из [sys.stdlib_module_names](https://docs.python.org/3.14/library/sys.html#sys.stdlib_module_names) и **106** документированных подмодулей из [справочника библиотеки](https://docs.python.org/3.14/library/index.html). Инвентаризация выполнена по CPython 3.14.11. Список включает платформенные, опциональные и внутренние модули. Тестовые модули и специальные имена перечислены отдельно. Удалённые модули исключены.

### Возможности по направлениям

| Направление | Примеры модулей Python | py.rs |
|---|---|---|
| Числа, статистика, случайные величины | `math`, `cmath`, `decimal`, `fractions`, `statistics`, `random` | 🟡 Только `math.sqrt` |
| Строки, кодировки, поиск и шаблоны | `string`, `re`, `codecs`, `unicodedata`, `textwrap`, `difflib` | 🟡 Часть `re.finditer` |
| Форматы данных и сериализация | `json`, `csv`, `tomllib`, `configparser`, `pickle`, `plistlib` | 🟡 Только `json.loads` |
| Очереди, коллекции и функциональное программирование | `collections`, `itertools`, `functools`, `operator`, `heapq`, `bisect` | ⬜ Нет |
| Даты, время и часовые пояса | `datetime`, `time`, `calendar`, `zoneinfo` | ⬜ Нет |
| Файлы, каталоги и потоки | `io`, `os`, `pathlib`, `glob`, `shutil`, `tempfile`, `mmap` | ⬜ Нет |
| Архивы и сжатие | `zipfile`, `tarfile`, `gzip`, `bz2`, `lzma`, `zlib`, `compression.zstd` | ⬜ Нет |
| Базы данных и постоянное хранение | `sqlite3`, `dbm`, `shelve`, `marshal` | ⬜ Нет |
| Хеширование, аутентификация и секреты | `hashlib`, `hmac`, `secrets` | ⬜ Нет |
| Сеть, HTTP, электронная почта и серверы | `socket`, `ssl`, `http`, `urllib`, `email`, `smtplib`, `wsgiref` | ⬜ Нет |
| XML, HTML, мультимедиа и интерфейсы | `xml`, `html`, `wave`, `colorsys`, `tkinter`, `turtle` | ⬜ Нет |
| Потоки, процессы, очереди и асинхронность | `threading`, `multiprocessing`, `concurrent.futures`, `subprocess`, `asyncio`, `queue` | ⬜ Нет |
| Типизация, аннотации и структуры данных | `typing`, `annotationlib`, `dataclasses`, `enum`, `abc` | ⬜ Нет |
| Среда исполнения, импорт и интроспекция | `sys`, `builtins`, `importlib`, `inspect`, `gc`, `weakref`, `sysconfig` | ⬜ Нет |
| Анализ исходника и инструменты разработки | `ast`, `tokenize`, `symtable`, `dis`, `py_compile`, `unittest`, `doctest` | ⬜ Нет |
| Отладка, логирование и профилирование | `pdb`, `traceback`, `logging`, `warnings`, `profile`, `cProfile`, `tracemalloc` | ⬜ Нет |
| Запуск программ и управление окружениями | `argparse`, `runpy`, `venv`, `ensurepip`, `site`, `zipapp` | ⬜ Нет |

### Доступные части стандартной библиотеки

- [ ] **Частично** `math` — `sqrt(x)` для поддерживаемых чисел, включая ошибку области определения. Другие функции и константы отсутствуют.
- [ ] **Частично** `json` — `loads(text)` для скаляров, массивов и вложенных объектов с сохранением порядка ключей. Нет `load`, `dump`, `dumps`, `JSONEncoder`, `JSONDecoder` и именованных параметров.
- [ ] **Частично** `re` — `finditer(pattern, text)` для части шаблонов с непустыми совпадениями, `group()` и `group(0)`. Нет полной семантики шаблонов CPython, флагов, групп захвата и остальных функций.

Отдельный модуль [pyrs](docs/pyrs-library-ru.md) предоставляет числовые массивы `i64array` и `f64array`. Это расширение проекта за пределами стандартной библиотеки Python.

### Модули верхнего уровня

🟡 Частично — `json`, `math`, `re`. Остальные имена в этой таблице имеют статус ⬜ Нет.

| Буква | Модули и пакеты без поддержки |
|---|---|
| A | `abc`, `annotationlib`, `antigravity`, `argparse`, `array`, `ast`, `asyncio`, `atexit` |
| B | `base64`, `bdb`, `binascii`, `bisect`, `builtins`, `bz2` |
| C | `cProfile`, `calendar`, `cmath`, `cmd`, `code`, `codecs`, `codeop`, `collections`, `colorsys`, `compileall`, `compression`, `concurrent`, `configparser`, `contextlib`, `contextvars`, `copy`, `copyreg`, `csv`, `ctypes`, `curses` |
| D | `dataclasses`, `datetime`, `dbm`, `decimal`, `difflib`, `dis`, `doctest` |
| E | `email`, `encodings`, `ensurepip`, `enum`, `errno` |
| F | `__future__`, `faulthandler`, `fcntl`, `filecmp`, `fileinput`, `fnmatch`, `fractions`, `ftplib`, `functools` |
| G | `gc`, `genericpath`, `getopt`, `getpass`, `gettext`, `glob`, `graphlib`, `grp`, `gzip` |
| H | `hashlib`, `heapq`, `hmac`, `html`, `http` |
| I | `idlelib`, `imaplib`, `importlib`, `inspect`, `io`, `ipaddress`, `itertools` |
| K | `keyword` |
| L | `linecache`, `locale`, `logging`, `lzma` |
| M | `mailbox`, `marshal`, `mimetypes`, `mmap`, `modulefinder`, `msvcrt`, `multiprocessing` |
| N | `netrc`, `nt`, `ntpath`, `nturl2path`, `numbers` |
| O | `opcode`, `operator`, `optparse`, `os` |
| P | `pathlib`, `pdb`, `pickle`, `pickletools`, `pkgutil`, `platform`, `plistlib`, `poplib`, `posix`, `posixpath`, `pprint`, `profile`, `pstats`, `pty`, `pwd`, `py_compile`, `pyclbr`, `pydoc`, `pydoc_data`, `pyexpat` |
| Q | `queue`, `quopri` |
| R | `random`, `readline`, `reprlib`, `resource`, `rlcompleter`, `runpy` |
| S | `sched`, `secrets`, `select`, `selectors`, `shelve`, `shlex`, `shutil`, `signal`, `site`, `smtplib`, `socket`, `socketserver`, `sqlite3`, `sre_compile`, `sre_constants`, `sre_parse`, `ssl`, `stat`, `statistics`, `string`, `stringprep`, `struct`, `subprocess`, `symtable`, `sys`, `sysconfig`, `syslog` |
| T | `_thread`, `tabnanny`, `tarfile`, `tempfile`, `termios`, `textwrap`, `this`, `threading`, `time`, `timeit`, `tkinter`, `token`, `tokenize`, `tomllib`, `trace`, `traceback`, `tracemalloc`, `tty`, `turtle`, `turtledemo`, `types`, `typing` |
| U | `unicodedata`, `unittest`, `urllib`, `uuid` |
| V | `venv` |
| W | `warnings`, `wave`, `weakref`, `webbrowser`, `winreg`, `winsound`, `wsgiref` |
| X | `xml`, `xmlrpc` |
| Z | `zipapp`, `zipfile`, `zipimport`, `zlib`, `zoneinfo` |

### Внутренние и платформенные компоненты CPython

⬜ Нет. Имена перечислены для проверки совместимости с кодом, который обращается к ним напрямую.

| Буква | Имена |
|---|---|
| A | `_abc`, `_aix_support`, `_android_support`, `_apple_support`, `_ast`, `_ast_unparse`, `_asyncio` |
| B | `_bisect`, `_blake2`, `_bz2` |
| C | `_codecs`, `_codecs_cn`, `_codecs_hk`, `_codecs_iso2022`, `_codecs_jp`, `_codecs_kr`, `_codecs_tw`, `_collections`, `_collections_abc`, `_colorize`, `_compat_pickle`, `_contextvars`, `_csv`, `_ctypes`, `_curses`, `_curses_panel` |
| D | `_datetime`, `_dbm`, `_decimal` |
| E | `_elementtree` |
| F | `_frozen_importlib`, `_frozen_importlib_external`, `_functools` |
| G | `_gdbm` |
| H | `_hashlib`, `_heapq`, `_hmac` |
| I | `_imp`, `_interpchannels`, `_interpqueues`, `_interpreters`, `_io`, `_ios_support` |
| J | `_json` |
| L | `_locale`, `_lsprof`, `_lzma` |
| M | `_markupbase`, `_md5`, `_multibytecodec`, `_multiprocessing` |
| O | `_opcode`, `_opcode_metadata`, `_operator`, `_osx_support`, `_overlapped` |
| P | `_pickle`, `_posixshmem`, `_posixsubprocess`, `_py_abc`, `_py_warnings`, `_pydatetime`, `_pydecimal`, `_pyio`, `_pylong`, `_pyrepl` |
| Q | `_queue` |
| R | `_random`, `_remote_debugging` |
| S | `_scproxy`, `_sha1`, `_sha2`, `_sha3`, `_signal`, `_sitebuiltins`, `_socket`, `_sqlite3`, `_sre`, `_ssl`, `_stat`, `_statistics`, `_string`, `_strptime`, `_struct`, `_suggestions`, `_symtable`, `_sysconfig` |
| T | `_threading_local`, `_tkinter`, `_tokenize`, `_tracemalloc`, `_types`, `_typing` |
| U | `_uuid` |
| W | `_warnings`, `_weakref`, `_weakrefset`, `_winapi`, `_wmi` |
| Z | `_zoneinfo`, `_zstd` |

### Документированные подмодули

⬜ Нет. Подмодули сгруппированы по корневому пакету. Даже при частичной поддержке корневого модуля его подмодули требуют отдельной реализации.

| Корневой пакет | Подмодули |
|---|---|
| `collections` | `collections.abc` |
| `compression` | `compression.zstd` |
| `concurrent` | `concurrent.futures`, `concurrent.interpreters` |
| `ctypes` | `ctypes.wintypes` |
| `curses` | `curses.ascii`, `curses.panel`, `curses.textpad` |
| `dbm` | `dbm.dumb`, `dbm.gnu`, `dbm.ndbm`, `dbm.sqlite3` |
| `email` | `email.charset`, `email.contentmanager`, `email.encoders`, `email.errors`, `email.generator`, `email.header`, `email.headerregistry`, `email.iterators`, `email.message`, `email.mime`, `email.mime.application`, `email.mime.audio`, `email.mime.base`, `email.mime.image`, `email.mime.message`, `email.mime.multipart`, `email.mime.nonmultipart`, `email.mime.text`, `email.parser`, `email.policy`, `email.utils` |
| `encodings` | `encodings.idna`, `encodings.mbcs`, `encodings.utf_8_sig` |
| `html` | `html.entities`, `html.parser` |
| `http` | `http.client`, `http.cookiejar`, `http.cookies`, `http.server` |
| `importlib` | `importlib.abc`, `importlib.machinery`, `importlib.metadata`, `importlib.resources`, `importlib.resources.abc`, `importlib.util` |
| `json` | `json.tool` |
| `logging` | `logging.config`, `logging.handlers` |
| `multiprocessing` | `multiprocessing.connection`, `multiprocessing.dummy`, `multiprocessing.managers`, `multiprocessing.pool`, `multiprocessing.shared_memory`, `multiprocessing.sharedctypes` |
| `os` | `os.path` |
| `pathlib` | `pathlib.types` |
| `string` | `string.templatelib` |
| `sys` | `sys.monitoring` |
| `test` | `test.regrtest`, `test.support`, `test.support.bytecode_helper`, `test.support.import_helper`, `test.support.os_helper`, `test.support.script_helper`, `test.support.socket_helper`, `test.support.threading_helper`, `test.support.warnings_helper` |
| `tkinter` | `tkinter.colorchooser`, `tkinter.commondialog`, `tkinter.dialog`, `tkinter.dnd`, `tkinter.filedialog`, `tkinter.font`, `tkinter.messagebox`, `tkinter.scrolledtext`, `tkinter.simpledialog`, `tkinter.ttk` |
| `unittest` | `unittest.mock` |
| `urllib` | `urllib.error`, `urllib.parse`, `urllib.request`, `urllib.response`, `urllib.robotparser` |
| `wsgiref` | `wsgiref.handlers`, `wsgiref.headers`, `wsgiref.simple_server`, `wsgiref.types`, `wsgiref.util`, `wsgiref.validate` |
| `xml` | `xml.dom`, `xml.dom.minidom`, `xml.dom.pulldom`, `xml.etree.ElementInclude`, `xml.etree.ElementTree`, `xml.parsers.expat`, `xml.parsers.expat.errors`, `xml.parsers.expat.model`, `xml.sax`, `xml.sax.handler`, `xml.sax.saxutils`, `xml.sax.xmlreader` |
| `xmlrpc` | `xmlrpc.client`, `xmlrpc.server` |

### Служебные модули вне sys.stdlib_module_names

- [ ] `__main__` — пространство имён запускаемой программы как импортируемый модуль.
- [ ] `sitecustomize`, `usercustomize` — настройка окружения при запуске.
- [ ] `test` — пакет регрессионных тестов CPython. Его документированные подмодули приведены выше.

## CLI

[Параметры Python](https://docs.python.org/3.14/using/cmdline.html) · [CLI py.rs](crates/pyrs-cli/src/main.rs)

- [x] Файл UTF-8, `-c CODE`, `-`, ввод до EOF и выбор файла после `--`.
- [x] `-h`, `--help`, `-V`, `--version`, `-VV` и вывод данных о сборке.
- [x] Собственные параметры py.rs — `--check`, `--emit-ast`, `--emit-bytecode`, `--stats`, `--engine`.
- [ ] **Частично** Коды выхода. Успех, ошибка программы и ошибка вызова CLI различаются. `SystemExit` и управление кодом выхода из Python отсутствуют.
- [ ] **Частично** `-c` исполняет переданный текст. Автоматическое снятие общего отступа Python 3.14 отсутствует.
- [ ] Интерактивная консоль, история, автодополнение, многострочный ввод, `-i` и `PYTHONSTARTUP`.
- [ ] `-m`, запуск каталога или ZIP, аргументы программы через `sys.argv`, `sys.orig_argv`.
- [ ] Параметры `-B`, `-E`, `-I`, `-O`, `-OO`, `-P`, `-R`, `-S`, `-W`, `-X`, `-b`, `-d`, `-q`, `-s`, `-u`, `-v`, `-x`.
- [ ] `-?`, `--help-all`, `--help-env`, `--help-xoptions` и `--check-hash-based-pycs`.
- [ ] Переменные окружения Python, пути загрузки, кодировки потоков, обработка сигналов, режим изоляции и кеш байткода CPython.

### Настройки CPython 3.14

⬜ Нет. Доступность этих параметров в CPython зависит от платформы и сборки. py.rs использует собственные параметры запуска.

| Настройки | Имена |
|---|---|
| `-X` | `faulthandler`, `showrefcount`, `tracemalloc`, `int_max_str_digits`, `importtime`, `dev`, `utf8`, `pycache_prefix`, `warn_default_encoding`, `no_debug_ranges`, `frozen_modules`, `perf`, `perf_jit`, `disable-remote-debug`, `cpu_count`, `presite`, `gil`, `thread_inherit_context`, `context_aware_warnings`, `tlbc` |
| Пути и запуск | `PYTHONHOME`, `PYTHONPATH`, `PYTHONSAFEPATH`, `PYTHONPLATLIBDIR`, `PYTHONSTARTUP`, `PYTHONPYCACHEPREFIX`, `PYTHONDONTWRITEBYTECODE`, `PYTHONNOUSERSITE`, `PYTHONUSERBASE`, `PYTHONEXECUTABLE`, `PYTHON_PRESITE`, `PYTHON_FROZEN_MODULES` |
| Консоль и кодировки | `PYTHONINSPECT`, `PYTHONUNBUFFERED`, `PYTHONIOENCODING`, `PYTHONCASEOK`, `PYTHONLEGACYWINDOWSFSENCODING`, `PYTHONLEGACYWINDOWSSTDIO`, `PYTHONCOERCECLOCALE`, `PYTHONUTF8`, `PYTHONWARNDEFAULTENCODING`, `PYTHON_COLORS`, `PYTHON_BASIC_REPL`, `PYTHON_HISTORY` |
| Настройки исполнения | `PYTHONOPTIMIZE`, `PYTHONHASHSEED`, `PYTHONINTMAXSTRDIGITS`, `PYTHON_CPU_COUNT`, `PYTHON_GIL`, `PYTHON_THREAD_INHERIT_CONTEXT`, `PYTHON_CONTEXT_AWARE_WARNINGS`, `PYTHON_JIT`, `PYTHON_TLBC` |
| Диагностика | `PYTHONBREAKPOINT`, `PYTHONDEBUG`, `PYTHONVERBOSE`, `PYTHONWARNINGS`, `PYTHONFAULTHANDLER`, `PYTHONTRACEMALLOC`, `PYTHONPROFILEIMPORTTIME`, `PYTHONASYNCIODEBUG`, `PYTHONMALLOC`, `PYTHONMALLOCSTATS`, `PYTHONDEVMODE`, `PYTHONNODEBUGRANGES`, `PYTHONPERFSUPPORT`, `PYTHON_PERF_JIT_SUPPORT`, `PYTHON_DISABLE_REMOTE_DEBUG`, `PYTHONDUMPREFS`, `PYTHONDUMPREFSFILE` |

## C API и ABI

Группы интерфейсов по [справочнику Python/C API](https://docs.python.org/3.14/c-api/index.html). Для py.rs пока отсутствуют все перечисленные группы.

- [ ] Заголовки `Python.h`, конфигурация, инициализация, финализация и встраивание интерпретатора.
- [ ] Объекты `PyObject`, типы, счётчики ссылок, владение, выделение памяти и сборка мусора.
- [ ] Абстрактный и конкретный API чисел, строк, последовательностей, словарей, множеств и буферов.
- [ ] Вызовы функций, `vectorcall`, разбор аргументов, создание значений и преобразования.
- [ ] Исключения, предупреждения, traceback, кадры, объекты кода и исполнение исходного текста.
- [ ] Модули расширения, многофазная инициализация, динамическая загрузка и состояние модуля.
- [ ] Потоки, GIL, свободная многопоточность, TLS, синхронизация и подинтерпретаторы.
- [ ] Трассировка, профилирование, мониторинг и отладка.
- [ ] Версионный ABI, Limited API, Stable ABI, `abi3` и совместимость нативных колёс.

## Экосистема

В этом разделе перечислены сценарии использования Python и сторонние инструменты.

- [x] Самостоятельное исполнение поддерживаемого подмножества на Linux x86-64 без установленного CPython.
- [x] Стековая VM, адаптивное исполнение и экспериментальный JIT части целочисленных циклов.
- [ ] **Частично** Сборки Linux GNU и musl. Проверка полного набора платформ и архитектур продолжается.
- [ ] **Не проверено** Windows, macOS, AArch64, Android, iOS и WebAssembly.
- [ ] `venv`, `ensurepip`, установка через `pip` и `uv`, wheels, `pyproject.toml`, метаданные и точки входа.
- [ ] Тесты сторонних пакетов через `pytest`, запуск `requests` и работа с зависимостями.
- [ ] Нативные расширения C, C++, Rust, PyO3, Cython и NumPy.
- [ ] FastAPI, Pydantic, ASGI, сетевые приложения и асинхронные серверы.
- [ ] Свободная многопоточность, подинтерпретаторы, постоянный кеш JIT и AOT-компиляция программ.

## Как обновить карту

При изменении поведения обновляйте соответствующие строки и [план](ROADMAP.md). Для нового сценария добавьте регрессионную проверку. Сохраняйте состав `semantics-v1` при сравнении разных ревизий.

```sh
cargo build --locked -p pyrs-cli --features cranelift
python3.14 tests/compatibility.py target/debug/pyrs
python3.14 tests/differential.py target/debug/pyrs
python3.14 tests/loop_oracle.py target/debug/pyrs
python3.14 tests/arrays.py target/debug/pyrs
```

Для сравнения нужен CPython 3.14.11. При явном Cargo target подставьте фактический путь к бинарнику. Для обновления каталога используйте `sys.stdlib_module_names`, объявления модулей в `Doc/library` и перечень встроенных функций в `Doc/builtins/functions.rst` из [закреплённого исходного дерева](https://github.com/python/cpython/tree/v3.14.11/Doc).
