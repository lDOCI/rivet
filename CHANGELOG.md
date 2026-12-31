# Changelog

Each release's section is also its description on GitHub. [Русский — ниже в каждом разделе.]

## v0.1.25-alpha

- AD5X IFS now offers 24 Z-Mod colours and a custom picker. Copy material and colour from another slot without moving filament or changing Spoolman links.
- The ∞ badge shows matching loaded spools. A light follows the confirmed change from the empty spool to the new one. Z-Mod controls the actual switch.
- A small surprise on the first print respects sound and firmware settings.
- Update all three printers with `rivet-ff.zip`. AD5X on Z-Mod remains experimental. USB and SSH installers are for AD5M and AD5M Pro only.

- В IFS на AD5X доступны 24 цвета Z-Mod и свой оттенок. Тип и цвет можно скопировать с другой катушки без подачи пластика и изменения привязок Spoolman.
- Значок ∞ отмечает катушки с одинаковым типом и цветом. Когда принтер подтверждает замену, светящаяся нить переходит от пустой катушки к новой. Переключением управляет Z-Mod.
- Для первой печати приготовили небольшой сюрприз с учётом настроек звука и прошивки.
- Для обновления всех трёх моделей используйте `rivet-ff.zip`. Поддержка AD5X с Z-Mod остаётся экспериментальной. Установка по USB и SSH доступна только на AD5M и AD5M Pro.

## v0.1.24-alpha

- On AD5X, empty IFS slots stay empty on screen while the active channel
  changes. Choose from 15 filament colours or tap “Your own” for a custom shade.
- On Z-Mod, saving the Z offset now checks the stored adjustment and reports
  the value for the next print, excluding temporary corrections. If Rivet
  cannot verify it, the screen tells you. Klipper Mod keeps its existing behaviour.
- Use `rivet-ff.zip` for updates on all three printers. AD5X support on Z-Mod
  remains experimental. USB and SSH installers are for AD5M and AD5M Pro only.

- На AD5X пустые слоты IFS больше не закрашиваются при смене активного канала.
  Для филамента доступны 15 цветов. Кнопка «Свой» открывает точный выбор оттенка.
- На Z-Mod при сохранении Z-offset экран проверяет записанное значение и
  показывает смещение для следующей печати без временной поправки. Если
  подтвердить сохранение не удалось, появится предупреждение. На Klipper Mod
  сохранение работает как раньше.
- Для обновления всех трёх моделей используйте `rivet-ff.zip`. Поддержка AD5X
  на Z-Mod остаётся экспериментальной. Установщики USB и SSH предназначены
  только для AD5M и AD5M Pro.

## v0.1.23-alpha

- In Settings → Screen, choose whether to show the light switch and part fan
  percentage during printing. Tap the fan to adjust it. Back returns to the
  screen you came from.
- The screensaver has its own fan setting. All three options default to off.
  The percentage shows the requested fan power, not measured RPM.
- The universal update for AD5M, AD5M Pro and AD5X is now called `rivet-ff.zip`.
  AD5X support remains experimental on Z-Mod. USB and SSH installers are for
  AD5M and AD5M Pro only.

- В «Настройки → Экран» можно включить кнопку света и процент обдува на
  экране печати. Нажмите на обдув, чтобы отрегулировать его. Кнопка «Назад»
  вернёт на экран, с которого вы открыли вентиляторы.
- Обдув на заставке включается отдельно. По умолчанию все три опции выключены.
  Процент показывает заданную мощность. По нему нельзя определить, вращается ли вентилятор.
- Общий архив обновления для 5M, 5M Pro и 5X теперь называется `rivet-ff.zip`.
  Поддержка 5X на Z-Mod пока экспериментальная. Установщики для USB и SSH
  предназначены только для 5M и 5M Pro.

## v0.1.22-alpha

- Rivet FF now supports experimental AD5X operation on Z-Mod. See the active IFS
  slot on the home and printing screens, manage filament and select the external
  spool. Spoolman swatches can show multiple colors.
- One update covers AD5M, AD5M Pro and AD5X. This release keeps the filename
  `rivet-ad5m.zip` and configures the next update to use `rivet-ff.zip`.
  AD5X requires Z-Mod integration. Older releases and the USB/SSH installers
  are for AD5M and AD5M Pro only.

- Добавили экспериментальную поддержку AD5X с Z-Mod. На главной и во время
  печати видна активная катушка IFS. Можно выбрать внешнюю катушку, загрузить
  и выгрузить филамент. У многоцветных катушек Spoolman видны все цвета.
- Для AD5M, AD5M Pro и AD5X теперь один архив обновления. В этом релизе он
  ещё называется `rivet-ad5m.zip`, со следующего — `rivet-ff.zip`.
  Для AD5X нужна поддержка в Z-Mod. Предыдущие релизы и установщики USB/SSH
  подходят только для AD5M и AD5M Pro.

## v0.1.21-alpha

- Add an optional, saved Large text setting under Screen: larger labels,
  stronger text contrast, wider navigation and roomier settings rows. Print
  actions use two rows in this mode. Files use two columns, bed-mesh actions stay
  visible beside the fixed map without the redundant explanatory paragraph,
  and motion actions stack vertically. Wi-Fi connection labels have room
  inside their buttons. The normal layout stays available. In large-text mode, widen the shaper results table
  and keep the PID Start action outside the scrolling settings. Compare 24
  normal-mode snapshots with v0.1.20: all are byte-for-byte identical.
- Keep long dialog button labels inside their buttons, with two-line wrapping.

- Check the firmware's saved resume temperature against the active G-code up to
  the paused byte position. Stream the file with bounded memory, so the check
  also works after a printer/Rivet restart and does not use a stale last-job
  profile. A normal matching pause resumes without an extra dialog.
- When temperatures differ (for example a replayed M25 saving 120°C in a 250°C
  print), show the temperatures before sending RESUME. After confirmation,
  update only the temperature fields in the actual RESUME state, preserve its
  other values, and wait for the selected temperature before resuming.
  A valid current temperature can be kept explicitly for a material change.
- Recheck the paused file, position and saved state before applying a choice;
  cancel leaves the print paused. Include Z-Mod's interactive resume button in
  the same protection. Shared handling covers the standard resume dictionaries
  of Z-Mod and Klipper Mod; firmware configuration is not rewritten.
- Add temperature-recovery, streaming-parser and UI regression coverage.
  Physical-printer verification remains pending.

**Русский.** В настройках экрана добавлен сохраняемый режим «Крупный текст»:
увеличенные подписи, высокий контраст, более широкое меню и увеличенные строки.
Кнопки печати в этом режиме расположены в два ряда, файлы — в две колонки.
На карте стола скрыто повторяющееся пояснение, её кнопки всегда видны.
Кнопки дополнительных действий перемещения стоят друг под другом.
Кнопка подключения Wi-Fi расширена, чтобы подпись помещалась целиком. Обычный режим доступен
как раньше. Таблица результатов шейперов расширена, а кнопка запуска PID
закреплена вне прокручиваемых параметров. Длинные надписи кнопок диалогов
переносятся внутри кнопок. 24 проверенных снимка обычного режима побайтово
совпадают с v0.1.20.

Перед продолжением сравниваются сохранённая температура и команды
активного G-code до места паузы. Проверка работает и после перезапуска, файл
читается частями. Если повторно исполненная пауза сохранила 120°C вместо 250°C,
экран покажет расхождение до отправки RESUME. После выбора обновляются только
температурные поля сохранённой паузы, остальные данные сохраняются. Продолжение
ждёт нагрева до выбранной температуры. Текущую допустимую температуру можно
оставить явно при смене материала. Обычная пауза с совпадающими температурами
не требует дополнительного выбора. Перед применением проверяется, что файл,
позиция и пауза не изменились; отмена оставляет принтер на паузе. Учтена кнопка
продолжения в диалоге Z-Mod. Поддержаны стандартные макросы Z-Mod и Klipper Mod,
конфигурация прошивки не перезаписывается. Проверка на физическом принтере предстоит.

## v0.1.20-alpha

- Show a filament operation dialog with preparation/heating, current and target
  nozzle temperatures, work in progress, and explicit completion after M400.
  Firmware LOAD_FILAMENT, UNLOAD_FILAMENT and PURGE_FILAMENT now share the
  manual-extrusion lock. Another load/unload, purge or resume cannot start until
  the preceding operation finishes. Emergency stop remains available.
- Give print resume ten minutes instead of the generic thirty-second RPC
  timeout, reject repeated requests and wait for the live print state to confirm
  resumption. A timeout or lost connection does not silently unlock another
  operation; a G-code error gets an additional motor-completion fence.
- Apply the shared behavior to Z-Mod and Klipper Mod. Firmware macros keep
  their heating and sensor policy. Add operation-gate and UI regression tests
  and Russian review snapshots. Physical-printer verification remains pending.

**Русский.** Добавлено окно состояния загрузки и выгрузки: подготовка, нагрев,
текущая и целевая температуры, выполнение и явное завершение после остановки
мотора. Штатные макросы загрузки, выгрузки и прогонки используют общую блокировку:
следующая операция и «Продолжить» ждут завершения предыдущей. Аварийная остановка
доступна в окне. Для продолжения печати увеличено ожидание ответа с 30 секунд
до 10 минут, повторные запросы заблокированы до подтверждения принтера.
При потере ответа завершение не объявляется автоматически. Изменения общие
для Z-Mod и Klipper Mod; правила нагрева и датчиков в макросах прошивки сохранены.
Добавлены проверки блокировки, завершения и интерфейса. Проверка на физическом
принтере предстоит. Источник ранее сообщённой цели 120 °C пока не установлен.

## v0.1.19-alpha

- Fix manual filament loading/unloading joining the final G-code state restore
  with the following M400. Klipper could read NAME=RIVETM400 and report an
  unknown G-code state after the motor finished. Keep the commands on separate
  lines, with regression coverage both with and without filament sensors.
  The shared fix applies to Klipper Mod and Z-Mod.

**Русский.** Исправлена ошибка Unknown gcode state после ручной загрузки или
выгрузки филамента: команда восстановления состояния склеивалась со следующим
M400 в NAME=RIVETM400. Команды разделены переносом строки. Исправление общее
для Klipper Mod и Z-Mod, проверены варианты с датчиками филамента и без них.

## v0.1.18-alpha

- Keep framebuffer page zero synchronized after display page flips. Z-Mod's web
  screen reads that fixed page, which could previously remain on an older menu
  while the physical display showed the next one. Hardware page flipping is
  retained. The mirror also works after fallback to a single visible page.
- Show current / selected bed temperature on the bed-mesh screen. On Home,
  current / target temperatures are more prominent while the heaters are on.
- Show an estimated countdown for the current vibration sweep, anchored to
  Klipper's frequency messages and configured sweep speed. Preparation,
  finishing and shaper calculation have separate states; reaching zero never
  claims that calibration has completed. The status text stays readable while
  the measurement button remains unavailable.
- Add file-backed multi-page framebuffer regression coverage, a sweep-state
  test, a UI check against repeated measurement starts, and review snapshots.
  Physical printer and live web-stream verification remain pending.

**Русский.** Первая видеостраница теперь обновляется вместе с видимым кадром:
трансляция Z-Mod больше не должна оставаться на старом меню из-за переключения
буферов Rivet. Переключение видеостраниц сохранено, учтён и переход к одному
буферу. На экране сетки показаны текущая и выбранная температуры стола, на
главной — более заметная пара текущей и целевой температур при нагреве.
В замере вибраций добавлен оценочный отсчёт для текущей оси, подготовка и расчёт
показаны отдельно. Контраст статуса повышен, повторный запуск остаётся
заблокированным. Проверка на физическом принтере и живой трансляции предстоит.

## v0.1.17-alpha

- Manual feed/retract and the filament wizard suspend enabled switch and motion
  sensors until physical motion finishes, then restore their previous state.
  Sensor names come from Klipper, for both Z-Mod and Klipper Mod. Firmware
  wrappers are bypassed via their configured original command so temporary
  changes do not become saved preferences. Already disabled sensors stay off.
- Wait for actual motor completion (M400) before restoring G-code/sensor state or
  unlocking the controls. Repeat moves, wizard completion and Resume wait too.
  The five-minute nozzle timeout now starts after manual motion finishes.
- If a manual G-code script fails, attempt to restore the suspended sensors and
  log any restoration failure. During active printing, manual controls retain
  the existing behavior and filament protection is never suspended.

**Русский.** Ручная подача, втягивание и мастер замены временно приостанавливают
срабатывания включённых датчиков наличия и движения до остановки мотора, затем
возвращают прежнее состояние. Общий путь работает с реальными датчиками обоих
модов; сохранённые настройки не меняются. Добавлено ожидание M400; повторная
подача, завершение мастера и продолжение печати ждут остановки мотора. Отсчёт
автоотключения сопла начинается после движения. При ошибке выполняется попытка
восстановить датчики. Во время активной печати ручное управление сохраняет
прежнее поведение, срабатывания датчиков не приостанавливаются.
Проверка на физическом принтере предстоит.

## v0.1.16-alpha

- Allow resuming after a filament-motion alarm when the presence switch sees
  filament. Motion sensors still trigger the runout screen, but their stale
  paused state no longer disables Resume. An enabled empty presence switch
  continues to block the button.
- Manual extrusion/retraction with heating now keeps the selected temperature
  target and starts at 10 °C below it, bounded by Klipper's minimum extrusion
  temperature. Targets at the minimum retain the full heating wait. This affects
  Rivet's own manual moves; firmware LOAD_FILAMENT/UNLOAD_FILAMENT macros retain
  their own heating sequences.
- Log resume requests with presence and motion sensor state.

**Русский.** Датчик движения больше не блокирует «Продолжить» после устранения
заедания прутка. Отсутствие прутка по включённому датчику наличия по-прежнему
блокирует кнопку. Ручная подача и втягивание с нагревом начинают движение за 10 °C
до цели, с учётом минимальной температуры экструзии Klipper. При цели на самом
минимуме сохранено полное ожидание нагрева. Макросы прошивки сохраняют собственный
порядок нагрева. В лог добавлены запросы продолжения и состояние датчиков.

## v0.1.15-alpha

- Fix missing completion sound on Z-Mod when MIDI_END is empty: Rivet now reads
  the saved melody setting instead of treating the conditional firmware call as
  an active tune. Configured firmware and custom end sounds retain ownership to
  avoid two players competing for the speaker.
- Read Z-Mod's current MIDI mute state. The sound test shows a message when the
  firmware has muted playback, without changing MUTE automatically. Use the
  bundled short Tone1.mid for Z-Mod tests and Rivet's completion signal.
- Log the Rivet version, completion sound preferences and playback decision to
  make future sound reports diagnosable. Klipper Mod keeps its existing path.

**Русский.** Исправлен пропуск сигнала окончания на Z-Mod при пустом MIDI_END:
Rivet учитывает сохранённую настройку мелодии. Если звук уже предусмотрен
прошивкой или пользовательским макросом, второй плеер не запускается. При MUTE
кнопка «Тест» сообщает, что звук заглушён прошивкой; сам MUTE не меняется.
Для теста и собственного сигнала Rivet на Z-Mod используется короткий Tone1.mid.
В лог добавлены версия Rivet, настройки и решение о воспроизведении.
Путь Klipper Mod сохранён. Проверки кода пройдены; проверка на принтере предстоит.

## v0.1.14-alpha

- Initialize AD5M backlight power on every Rivet launch, including watchdog and
  update restarts, with a brief off/settle/on sequence before restoring the
  detected brightness. The firmware launchers already use this sequence to
  prevent the LCD driver from retaining an inverted brightness scale, but Rivet
  previously relied on service startup to perform it. Z-Mod's direct display
  path did not have it.
- The initialization is shared by the Klipper Mod tool, Z-Mod's Allwinner display
  driver and sysfs backlights. Tests cover the startup protocol, increasing raw
  brightness for both tool/display paths, and sysfs brightness retention across
  startup and sleep/wake. Physical panel verification remains pending.

**Русский.** Подсветка AD5M теперь инициализируется при каждом запуске Rivet, в том
числе после обновления и перезапуска watchdog: краткое выключение, пауза и включение
с восстановлением считанной яркости. Такой порядок уже используют штатные
стартовые скрипты, чтобы драйвер LCD не оставался с перевёрнутой шкалой яркости.
Раньше Rivet полагался на запуск службы, а прямой путь Z-Mod этого шага не имел.
Общая инициализация действует для утилиты Klipper Mod, драйвера Allwinner на Z-Mod
и sysfs. Добавлены проверки протокола запуска, направления числовой шкалы и
сохранения яркости sysfs после запуска и сна. Проверка на физической панели ещё
предстоит.

## v0.1.13-alpha

- Firmware dialogs, including Z-Mod's interrupted-print recovery prompt, now hide
  the changing screen underneath. This prevents the heating dial and print screen
  from being redrawn through the dialog on the printer's software renderer.
- While a firmware prompt is pending, Rivet blocks new file/repeat-print requests,
  starting the queue and adding jobs to a queue that could immediately run them.
  It waits for Klipper's prompt_end acknowledgement before allowing new starts.
  Recovery actions, cancellation and emergency stop remain available.
- Firmware dialogs include an emergency-stop button with the configured hold
  behavior, since the normal navigation rail is hidden behind the dialog.

**Русский.** Окна макросов, включая восстановление прерванной печати Z-Mod, теперь
скрывают обновляющийся экран под ними: кольцо нагрева и экран печати больше не
перерисовываются поверх окна. Пока диалог не закрыт Klipper, Rivet блокирует запуск
файла, повторную печать, запуск очереди и добавление в неё заданий. Кнопки диалога,
отмена и аварийная остановка остаются доступны. В самом окне добавлена аварийная
остановка с учётом настройки удержания. Защита относится к запросам из Rivet;
команды, отправленные другими клиентами, остаются под управлением прошивки.

## v0.1.12-alpha

- Save Z-offset now follows Z-Mod's own persistence: adjustments are already saved
  by its SET_GCODE_OFFSET wrapper, and Save enables LOAD_ZOFFSET for the next
  START_PRINT. It no longer applies the offset to the probe or endstop, calls
  SAVE_CONFIG or schedules a restart on Z-Mod. This avoids the reported
  position_endstop conflict with an included configuration value.
- Klipper Mod keeps its existing save path, including deferring SAVE_CONFIG until
  printing ends. Regression tests cover both firmware paths and probe homing.

**Русский.** «Сохранить Z-offset» теперь использует механизм Z-Mod: коррекция уже
записывается его SET_GCODE_OFFSET, а кнопка включает LOAD_ZOFFSET для загрузки при
следующем START_PRINT. На Z-Mod больше не меняется калибровка датчика или концевика,
не вызывается SAVE_CONFIG и не планируется перезапуск после печати. Это устраняет
путь, приводивший к конфликту position_endstop со значением во включённом конфиге.
Для Klipper Mod прежнее сохранение оставлено, включая отложенный SAVE_CONFIG после
печати. Проверки покрывают оба варианта прошивки и парковку Z по датчику.

## v0.1.11-alpha

- Rivet skips its extra completion sound when END_PRINT or one of its helper macros
  already contains audio playback, avoiding competing tunes on the same buzzer.
  Conditional firmware audio keeps the firmware's own mute policy.
- Turning Sounds off and on restores Rivet's completion sound without a restart;
  the master switch and completion-sound preference are kept separately.
- Test sound uses the firmware's default PLAY_MIDI when available, with M300 as a
  fallback. Physical playback has not yet been verified; the cause of silent M300
  playback remains unconfirmed.

**Русский.** Rivet не добавляет свой сигнал окончания, если звук уже предусмотрен в
END_PRINT или вызываемых им вспомогательных макросах. Это предотвращает конкуренцию
двух мелодий за одну пищалку; условный звук остаётся под управлением прошивки.
После выключения и включения «Звуков» сигнал Rivet восстанавливается без перезапуска:
общий переключатель и настройка сигнала окончания теперь независимы.
«Проверить звук» использует PLAY_MIDI с мелодией по умолчанию прошивки, если макрос
доступен, иначе M300. Воспроизведение на принтере пока не проверено; причина тишины
при M300 ещё не подтверждена.

## v0.1.10-alpha

- Favourite macros: a star on each macro, and a Favourites tab beside All; it opens on
  the favourites when there are any. Kept on the printer.
- Motors switch off by themselves outside a print: 10 seconds after parking from Rivet's
  menu with nothing moved since, 2 minutes after moving by hand. Klipper Mod waits 10
  minutes without any command, and heating, extruding or a PID test start that over, so
  the steppers kept whining. Never while printing or paused, while Klipper runs G-code, or
  with a paper test of Z open.
- A test checks that every character the screens show is in the font built into Rivet
  (the printer has no other).

**Русский.** Избранные макросы: звёздочка у каждого макроса и вкладка «Избранные» рядом со
«Все»; открывается на избранных, если они есть. Хранится на принтере. Моторы отключаются
сами вне печати: через 10 секунд после парковки из меню Rivet, если с тех пор ничего не
двигали, и через 2 минуты после движения кнопками. Klipper Mod ждёт 10 минут без команд,
а нагрев, выдавливание или PID начинают отсчёт заново, и шаговики пищали. Не отключаются
во время печати и паузы, пока Klipper выполняет команды и пока открыта ручная подстройка
Z. Тест следит, чтобы все символы на экранах были во встроенном шрифте (другого на
принтере нет).

## v0.1.9-alpha

- A dialog or the number keypad no longer lets the screen under it show through: the
  heating dial was drawn over the keypad and wiped out a key. The screen under a dialog is
  not drawn now; the dialog sits on a plain dark background.
- Print buttons: four tiles of one width with a smaller label, so "Resume" and "Tune" fit
  (in Russian they ran out of the tile).
- Screensaver: hours left fit ("10 h 47 min" lost its last letters).
- Purge lengths are kept across restarts: the chosen length and the custom one on the
  Extruder screen, and the load wizard's purge.

**Русский.** Окна и клавиатура больше не просвечивают: кольцо нагрева рисовалось поверх
клавиатуры и стирало клавишу. Экран под окном теперь не рисуется, окно стоит на тёмном
фоне. Кнопки на экране печати одной ширины с подписью помельче, «Продолжить» и
«Подстройка» влезают. На заставке влезает время с часами («10 ч 47 мин» обрезалось).
Длина протяжки помнится после перезапуска: выбранная и своя на экране экструдера и в
мастере загрузки.

## v0.1.8-alpha

- Rivet crashed on the "printer has stopped" screen: Klipper's message was set in a
  monospace font the printer does not have. With Klipper shut down, Rivet restarted and
  crashed again until Klipper came back, and the watchdog rolled the update back. A test
  now keeps the screens to the font built into Rivet.

**Русский.** Rivet падал на экране «Принтер остановлен»: сообщение Klipper было набрано
моноширинным шрифтом, которого на принтере нет. Пока Klipper стоял, Rivet перезапускался
и падал снова, а сторож откатывал обновление. Теперь тест следит, чтобы экраны
использовали только встроенный в Rivet шрифт.

## v0.1.7-alpha

- Moving the head or the bed by hand stops at the endstop. Klipper Mod's AD5M allows X and
  Y 2 mm past it and Z 10 mm, so a jog from home drove the carriage into the frame.
- Motion: the bed buttons read "Bed up" on top and "Bed down" below, as the bed moves (Z+
  lowers the AD5M's bed).
- Keypad: Done with nothing typed keeps the value shown (a custom purge length could not
  be confirmed).
- Load wizard: Pull is available 10 °C before the target, not 5.
- A nozzle heated by hand to extrude switches off 5 minutes after the last extrusion (not
  while printing); the Extruder screen shows when.
- Light: "Turn on when the printer starts" is hidden where Klipper switches the light on
  by itself (the AD5M's config does).

**Русский.** Движение головы и стола кнопками останавливается на концевике: в Klipper Mod
у AD5M разрешено проехать за него на 2 мм по X и Y и на 10 мм по Z, и с дома каретка
билась в корпус. Кнопки стола: сверху «Стол ↑», снизу «Стол ↓», как он едет (Z+ у AD5M
опускает стол). Клавиатура: «Готово» без ввода принимает показанное значение (своя длина
протяжки не подтверждалась). Мастер загрузки: «Протянуть» доступна за 10 °C до цели, а не
за 5. Сопло, нагретое вручную для выдавливания, само выключается через 5 минут после
последнего выдавливания (не во время печати), экран экструдера показывает, когда. Свет:
«Включать при включении принтера» скрыт, где Klipper сам включает свет при старте (у AD5M
так в конфиге).

## v0.1.6-alpha

- Bed mesh and bed screws are probed as the firmware's own leveling does: the bed at the
  heat set on the screen, the nozzle heated to 230 °C and wiped on the bed's edge, then
  cooled, the load cell zeroed (Z-Mod's `AUTO_FULL_BED_LEVEL`, Klipper Mod's
  `AUTO_BED_LEVEL`). They used to probe a cold bed with whatever was on the nozzle.
- Bed screws are worked out from the mesh, as the Flashforge Calibration Assistant does:
  minutes to turn each screw, and on each screw head a wedge that grows to the angle (red
  clockwise lowers the corner, green anticlockwise raises it).
- Probe accuracy: the load cell is zeroed and the check starts 5 mm over the middle of the
  bed. Unzeroed, it triggered in the air while the bed was coming up (a spread of 219 mm).
- Sensors: the runout switch and the motion sensor each have their own switch; only the
  first one showed before.
- Purging: 25/50/100 mm in the load wizard and 10–100 mm on the Extruder screen, and any
  length up to 500 mm on the keypad (*Custom…*).

**Русский.** Карта стола и винты снимаются так же, как это делает сама прошивка: стол
нагревается до температуры, заданной на экране, сопло нагревается до 230 °C, вытирается о
край стола и остывает, тензодатчик обнуляется (`AUTO_FULL_BED_LEVEL` в Z-Mod, `AUTO_BED_LEVEL`
в Klipper Mod). Раньше снимались на холодном столе с тем, что осталось на сопле. Винты
считаются по карте, как в Flashforge Calibration Assistant: сколько минут крутить каждый, и
на каждом винте растёт сектор до нужного угла (красный по часовой опускает угол, зелёный
против часовой поднимает). Проверка точности датчика: тензодатчик обнуляется, проверка
начинается в 5 мм над серединой стола; без обнуления он срабатывал в воздухе, пока стол ехал
(разброс 219 мм). Датчики: у датчика обрыва и датчика движения свои переключатели, раньше был
виден только первый. Протяжка: 25/50/100 мм в мастере загрузки, 10–100 мм на экране
экструдера и любая длина до 500 мм с клавиатуры («Своя…»).

## v0.1.5-alpha

- Brightness at 100 % switched the screen off (the panel goes dark at the top of the driver's
  scale); 100 % is now just below it, with no visible difference.
- PID: the nozzle's and the bed's temperatures and the part fan (in %) are each set, also for
  Both, as in Fluidd.
- Checking for updates shows that it runs and what it found.
- Settings › Updates offered an older Rivet as an update when Moonraker still had stale
  versions; an update is now shown only when it is newer.

**Русский.** Яркость 100 % выключала экран (у панели край шкалы драйвера); теперь 100 % чуть
ниже края, разницы на глаз нет. PID: температура сопла, температура стола и обдув (в %)
задаются отдельно, в том числе для «Оба», как во Fluidd. Проверка обновлений показывает, что
идёт, и что нашла. Настройки › Обновления предлагали «обновиться» на более старый Rivet, пока у
Moonraker были устаревшие версии; теперь обновление показывается, только если оно новее.

## v0.1.4-alpha

- Z-Mod: the part fan is `fanM106`, which Z-Mod's M106 drives. Rivet showed Klipper's `fan` as the
  part fan and `fanM106` as one more fan, so turning `fanM106` did not move the part fan's bar. It
  is now the part fan, shown once.
- Motion: the big buttons move by 10, 50 or 100 mm (the step button in the corner), to run an axis
  end to end after greasing it.

**Русский.** Z-Mod: обдув модели — это `fanM106`, им управляет M106 Z-Mod. Rivet показывал
обдувом `fan` Klipper, а `fanM106` отдельным вентилятором, поэтому `fanM106` не двигал полоску
обдува. Теперь он и есть обдув, показан один раз. Движение: большие кнопки двигают на 10, 50 или
100 мм (кнопка шага в углу), чтобы прогнать ось из конца в конец после смазки.

## v0.1.3-alpha

- Files from OrcaSlicer with several filaments: the material and the filament's name showed as a raw
  list (`["PETG", "PETG"]`, `\u041d…`); now "PETG" and the name.
- Language: with none chosen in Rivet, it follows Fluidd's or Mainsail's (Klipper Mod has no system
  language), instead of English.
- Time zone: Klipper Mod's zone was never recognised, so the clock stayed hidden; it is now, and it
  can be chosen in Settings › Language and time.
- `RIVET_SCREEN ACTION=OFF|ON|RESTART` from the console of Fluidd or Mainsail.
- PID calibration of both heaters with one Start (the nozzle, then the bed). The screen no longer
  goes to sleep while a calibration runs, and a long one (a bed PID test) is no longer reported
  finished after 10 minutes while Klipper still runs it.
- The Files screen takes 12 MB instead of 17: card previews are decoded at the size the card shows.
- A small watchdog program (`rivet-watchdog`, 0.3 MB instead of 1.6) instead of a shell loop that
  woke every 5 seconds; it comes with updates, together with the start script.

**Русский.** Файлы OrcaSlicer с несколькими филаментами: материал и название филамента
показывались сырым списком (`["PETG", "PETG"]`, `\u041d…`); теперь «PETG» и название. Язык: если
он не выбран в Rivet, берётся язык Fluidd или Mainsail (у Klipper Mod нет системного языка), а не
английский. Часовой пояс: пояс Klipper Mod не распознавался, и часы были скрыты; теперь
распознаётся и выбирается в Настройки › Язык и время. `RIVET_SCREEN ACTION=OFF|ON|RESTART` из
консоли Fluidd или Mainsail. Калибровка PID обоих нагревателей одной кнопкой (сопло, потом
стол); экран не засыпает во время калибровки, а долгая калибровка (PID стола) больше не
считается законченной через 10 минут, пока Klipper её ещё делает. Экран «Файлы» занимает 12 МБ
вместо 17: превью карточек распаковываются в размере карточки. Маленький сторож (`rivet-watchdog`, 0,3 МБ вместо 1,6) вместо цикла на shell, который
просыпался каждые 5 секунд; он приходит с обновлениями вместе со скриптом запуска.

## v0.1.2-alpha

- Z-Mod: the screen's backlight stayed off. Z-Mod has its own `backlight` command in the place
  where Klipper Mod keeps another one, taking percent instead of 0–255; Rivet now tells them apart
  by their answer and, on Z-Mod, drives the display's backlight directly.

**Русский.** Z-Mod: подсветка экрана оставалась выключенной. У Z-Mod своя команда `backlight` там
же, где у Klipper Mod другая, и она принимает проценты, а не 0–255; теперь Rivet различает их по
ответу и на Z-Mod управляет подсветкой дисплея напрямую.

## v0.1.1-alpha

- Pause at layer: the row was missing during a print whose slicer writes no layer numbers
  (OrcaSlicer by default). Rivet tells Klipper the layer count from the file, but the one it
  sent as the file loaded could be lost; it now checks and sends it again until Klipper has it.
- Installing from a USB stick: a stick with a partition table may be seen too late by Klipper
  Mod; the instructions now say to format it without one.

**Русский.** Пауза на слое: строки не было во время печати, если слайсер не записал номера
слоёв (OrcaSlicer по умолчанию). Rivet сообщает Klipper число слоёв из файла, но сообщение,
отправленное в момент загрузки файла, могло потеряться; теперь он проверяет и повторяет, пока
Klipper его не запомнит. Установка с флешки: флешку с таблицей разделов Klipper Mod может не
успеть увидеть; в инструкции теперь сказано, как отформатировать её без таблицы.

## v0.1.0-alpha

First public release, for the Flashforge Adventurer 5M / 5M Pro with Klipper Mod.

- Every screen of a printer screen: printing and tuning, files with previews and USB, heating,
  motion, extruder and filament wizard, fans, light, calibrations (bed mesh, screws, input
  shaper with graphs, belts, PID, pressure advance, load cell, TMC), macros, console, history,
  sensors, maintenance, drying, Spoolman, settings (Wi-Fi, screen, lock, sound, language, themes,
  updates, system). Rows appear only for what the printer has.
- Touch made for the AD5M's resistive panel: taps beside a button go to it, a press stays on its
  button, nine-point calibration on the screen, a touch test screen.
- Install and remove from a USB stick, or over ssh.
- Updates from GitHub through Moonraker (the screen, Fluidd or Mainsail), with a checksum check and
  an automatic return to the last version that worked.
- Ready for Z-Mod to offer as one of its screens ([docs/integration.md](docs/integration.md)).
- English and Russian.

**Русский.** Первый публичный релиз для Flashforge Adventurer 5M / 5M Pro с Klipper Mod.
Все экраны экрана принтера: печать и подстройка, файлы с превью и флешкой, нагрев, движение,
экструдер и мастер заправки, вентиляторы, свет, калибровки (карта стола, винты, input shaper с
графиками, ремни, PID, pressure advance, тензодатчик, TMC), макросы, консоль, история, датчики,
обслуживание, сушка, Spoolman, настройки (Wi-Fi, экран, блокировка, звук, язык, темы, обновления,
система); строки появляются, только если у принтера это есть. Тач под резистивную панель AD5M:
касания рядом с кнопкой попадают в неё, нажатие остаётся на своей кнопке, калибровка по девяти
точкам на экране, тест касаний. Установка и удаление с флешки или по ssh. Обновления с GitHub
через Moonraker (с экрана, из Fluidd или Mainsail) с проверкой контрольной суммы и
автоматическим возвратом к последней рабочей версии. Готов к тому, чтобы Z-Mod предлагал его
как один из своих экранов ([docs/integration.ru.md](docs/integration.ru.md)). Русский и английский.
