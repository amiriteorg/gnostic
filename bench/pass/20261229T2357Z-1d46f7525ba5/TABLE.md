# Every gate on source `1d46f7525ba5`

Started 2026-12-29T23:57:55Z, ended 2026-12-30T00:17:01Z. macos aarch64 Apple M5 Pro 27.2.1.
Full source digest: `1d46f7525ba5048a635a86c16218e3c61281b391c0a5a099c06ee203afa98f68`. The digest covers every .rs, .toml, .json and .wgsl file of the programs.

| Ticket | Check | Result | Gates | Time | Log |
|---|---|---|---|---|---|
| E01 | audit | passed | 20 of 20 | 0 s | [log](log/audit.txt) |
| E02 | format | passed |  | 0 s | [log](log/format.txt) |
| E02 | lint | passed |  | 2 s | [log](log/lint.txt) |
| E02 | lint-web | passed |  | 1 s | [log](log/lint-web.txt) |
| E02 | tests | passed | 129 of 129 | 109 s | [log](log/tests.txt) |
| E04 | r01 | passed | 39 of 39 | 0 s | [log](log/r01.txt) |
| E04 | precice | passed |  | 6 s | [log](log/precice.txt) |
| E04 | r01-table | passed | 22 of 22 | 0 s | [log](log/r01-table.txt) |
| E07 | line | passed | 21 of 21 | 5 s | [log](log/line.txt) |
| E07 | dram | passed | 48 of 48 | 5 s | [log](log/dram.txt) |
| E07 | r04 | passed | 67 of 67 | 19 s | [log](log/r04.txt) |
| E03 | board | passed | 50 of 50 | 45 s | [log](log/board.txt) |
| E03 | copper | passed |  | 1 s | [log](log/copper.txt) |
| E03 | section | passed |  | 1 s | [log](log/section.txt) |
| E08 | board-read-01 | passed | 37 of 37 | 48 s | [log](log/board-read-01.txt) |
| E08 | run | passed |  | 4 s | [log](log/run.txt) |
| E08 | branch | passed |  | 4 s | [log](log/branch.txt) |
| E08 | compare | passed |  | 1 s | [log](log/compare.txt) |
| E08 | field | passed |  | 58 s | [log](log/field.txt) |
| E05 | optics | passed | 42 of 42 | 125 s | [log](log/optics.txt) |
| E05 | die | passed | 15 of 15 | 4 s | [log](log/die.txt) |
| E05 | look | passed | 86 of 86 | 1141 s | [log](log/look.txt) |
| E05 | motion | passed | 45 of 45 | 504 s | [log](log/motion.txt) |
| E06 | registration | passed | 17 of 17 | 4 s | [log](log/registration.txt) |
| E06 | trips | passed | 28 of 28 | 451 s | [log](log/trips.txt) |
| E09 | journey | passed | 33 of 33 | 190 s | [log](log/journey.txt) |

Not run, and why: Xyce (no build for Apple Silicon inside the tool limit), pbrt-v4, KiCad itself, continuous
integration on other systems, the Linux host and the RTX laptop named in 13C.

## E04, r01: 39 of 39

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| monolithic: largest temperature error | 4.04803e-07 K | 1e-06 | AtMost | ok |
| monolithic against the closed form at 20 s | 6.82121e-13 K | 1e-09 | AtMost | ok |
| partitioned, 100 ms windows: largest temperature error | 2.86274e-07 K | 1e-05 | AtMost | ok |
| partitioned, 100 ms windows: error falls with the window | 1.18529e-07 K | 1.79769e+308 | AtMost | ok |
| partitioned, 100 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 | ok |
| partitioned, 100 ms windows: energy out of balance | 1.27898e-12 J | 0.213649 | AtMost | ok |
| partitioned, 50 ms windows: largest temperature error | 3.75172e-07 K | 1e-05 | AtMost | ok |
| partitioned, 50 ms windows: error falls with the window | 2.96303e-08 K | 1.18529e-07 | AtMost | ok |
| partitioned, 50 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 | ok |
| partitioned, 50 ms windows: energy out of balance | 3.9222e-12 J | 0.213649 | AtMost | ok |
| partitioned, 25 ms windows: largest temperature error | 3.97395e-07 K | 1e-05 | AtMost | ok |
| partitioned, 25 ms windows: error falls with the window | 7.40715e-09 K | 2.96303e-08 | AtMost | ok |
| partitioned, 25 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 | ok |
| partitioned, 25 ms windows: energy out of balance | 8.6402e-12 J | 0.213649 | AtMost | ok |
| windows rejected when one is forced at 1 s | 1 1 | 1 | Within: 0.0 | ok |
| history after the forced rejection is identical | 1 yes | 1 | Within: 0.0 | ok |
| power feedback has the right direction | 1 yes | 1 | Within: 0.0 | ok |
| frozen feedback at 20 s | 319.865 K | 319.865 | Within: 1e-05 | ok |
| frozen feedback tends to 320 K (at 100 s) | 320 K | 320 | Within: 1e-05 | ok |
| active feedback differs from the frozen control | 1.65537 K | 1 | AtLeast | ok |
| monolithic: largest temperature error | 3.85204e-07 K | 1e-06 | AtMost | ok |
| partitioned, 100 ms windows: largest temperature error | 4.33173e-07 K | 1e-05 | AtMost | ok |
| partitioned, 100 ms windows: error falls with the window | 1.06916e-07 K | 1.79769e+308 | AtMost | ok |
| partitioned, 100 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 | ok |
| partitioned, 100 ms windows: energy out of balance | 7.95808e-13 J | 0.188624 | AtMost | ok |
| partitioned, 50 ms windows: largest temperature error | 3.87035e-07 K | 1e-05 | AtMost | ok |
| partitioned, 50 ms windows: error falls with the window | 2.67298e-08 K | 1.06916e-07 | AtMost | ok |
| partitioned, 50 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 | ok |
| partitioned, 50 ms windows: energy out of balance | 2.84217e-12 J | 0.188624 | AtMost | ok |
| partitioned, 25 ms windows: largest temperature error | 3.85668e-07 K | 1e-05 | AtMost | ok |
| partitioned, 25 ms windows: error falls with the window | 6.68263e-09 K | 2.67298e-08 | AtMost | ok |
| partitioned, 25 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 | ok |
| partitioned, 25 ms windows: energy out of balance | 2.64322e-12 J | 0.188624 | AtMost | ok |
| windows rejected when one is forced at 1 s | 1 1 | 1 | Within: 0.0 | ok |
| history after the forced rejection is identical | 1 yes | 1 | Within: 0.0 | ok |
| power feedback has the right direction | 1 yes | 1 | Within: 0.0 | ok |
| frozen feedback at 20 s | 319.865 K | 319.865 | Within: 1e-05 | ok |
| frozen feedback tends to 320 K (at 100 s) | 320 K | 320 | Within: 1e-05 | ok |
| active feedback differs from the frozen control | 1.33946 K | 1 | AtLeast | ok |

## E07, line: 21 of 21

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| matched: first arrival at the far end | 577.75 ps | 577.75 | Within: 5.777499604639411 | ok |
| matched: arrival against the docket's 578 ps | 577.75 ps | 578 | Within: 1.0 | ok |
| matched: far end level | 0.5 V | 0.5 | Within: 1e-06 | ok |
| matched: reflection | 0 1 | 0 | Within: 1e-09 | ok |
| open end: reflection | 1 1 | 1 | Within: 1e-09 | ok |
| shorted end: reflection | -1 1 | -1 | Within: 1e-09 | ok |
| 100 ohm end: reflection | 0.333333 1 | 0.333333 | Within: 1e-09 | ok |
| open end: energy out of balance | 0.000364737 pJ | 0.0115382 | AtMost | ok |
| impedance from the radii | 50 ohm | 50 | Within: 1e-09 | ok |
| delay of 100 mm from the radii | 577.75 ps | 577.75 | Within: 1e-06 | ok |
| power through the cross-section | 0.005 W | 0.005 | Within: 5e-09 | ok |
| copper skin depth at 1 GHz | 2.08981 um | 2.09 | Within: 0.005 | ok |
| skin depth from the diffusion equation | 2.08965 um | 2.08981 | Within: 0.0209 | ok |
| leak only: error falls when the cells are halved | 5.02229 1 | 3 | AtLeast | ok |
| with skin effect: error falls when the cells are halved | 2.82206 1 | 2.82843 | Within: 0.3 | ok |
| lossy line at 0.5 GHz: attenuation | 0.0822283 Np/m | 0.0821258 | Within: 0.0008212584042332176 | ok |
| lossy line at 0.5 GHz: delay | 5.7921 ns/m | 5.79209 | Within: 0.05792092359433981 | ok |
| lossy line at 1 GHz: attenuation | 0.101258 Np/m | 0.101111 | Within: 0.001011112747674886 | ok |
| lossy line at 1 GHz: delay | 5.78783 ns/m | 5.78782 | Within: 0.057878232737557725 | ok |
| lossy line at 2 GHz: attenuation | 0.128191 Np/m | 0.12798 | Within: 0.0012797977875640184 | ok |
| lossy line at 2 GHz: delay | 5.78481 ns/m | 5.7848 | Within: 0.057848018722493 | ok |

## E07, dram: 48 of 48

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| stored 1: bit line | 0.54545 V | 0.54545 | Within: 0.0001 | ok |
| stored 1: cell | 0.545451 V | 0.54545 | Within: 0.0001 | ok |
| stored 1: charge | 149.999 fC | 150 | Within: 0.15 | ok |
| stored 1: heat in the access device | 2.84091 fJ | 2.84091 | Within: 0.02840909090909091 | ok |
| stored 0: bit line | 0.454552 V | 0.45455 | Within: 0.0001 | ok |
| stored 0: cell | 0.454551 V | 0.45455 | Within: 0.0001 | ok |
| stored 0: charge | 125.002 fC | 125 | Within: 0.125 | ok |
| stored 0: heat in the access device | 2.84091 fJ | 2.84091 | Within: 0.02840909090909091 | ok |
| stored 1: the same bit comes back | 1 yes | 1 | Within: 0.0 | ok |
| stored 1: pair apart before the amplifiers | 45.4243 mV | 45.4545 | Within: 0.1 | ok |
| stored 1: cell restored after | 12.8824 ns | 32 | AtMost | ok |
| stored 1: cell away from its rail when closed | 0.00565214 mV | 50 | AtMost | ok |
| stored 1: cell drift over three reads | 9.3201e-09 mV | 1 | AtMost | ok |
| stored 1: energy out of balance | 3.65002e-06 fJ | 0.474346 | AtMost | ok |
| stored 1: restore time moves when the step is halved | 0.0122146 ps | 128.823 | AtMost | ok |
| stored 0: the same bit comes back | 1 yes | 1 | Within: 0.0 | ok |
| stored 0: pair apart before the amplifiers | -45.4462 mV | -45.4545 | Within: 0.1 | ok |
| stored 0: cell restored after | 10.5971 ns | 32 | AtMost | ok |
| stored 0: cell away from its rail when closed | 0.00259356 mV | 50 | AtMost | ok |
| stored 0: cell drift over three reads | 2.33019e-15 mV | 1 | AtMost | ok |
| stored 0: energy out of balance | 3.08163e-06 fJ | 0.476247 | AtMost | ok |
| stored 0: restore time moves when the step is halved | 0.0116201 ps | 105.971 | AtMost | ok |
| without restore: margin of a second read | 4.13042 mV | 4.13223 | Within: 0.1 | ok |
| drop in 64 ms at 358 K, junction only | 0.199683 V | 0.199683 | Within: 0.00019968340600661175 | ok |
| holding time for 10 K less | 2 1 | 2 | Within: 0.02 | ok |
| margin falls with every delay from 0 to 128 ms | 1 yes | 1 | Within: 0.0 | ok |
| a one survives 64 ms at 358 K with 10 mV of mismatch | 1 yes | 1 | Within: 0.0 | ok |
| 10 mV mismatch: a one is lost below | 0.555115 V | 0.61 | AtMost | ok |
| 10 mV mismatch: higher than without mismatch by | 67.8406 mV | 11 | AtLeast | ok |
| small mismatch: 2 mV moves it twice as far as 1 mV | 2.00225 1 | 2 | Within: 0.1 | ok |
| delay at which the one is lost, 358 K | 142.589 ms | 64 | AtLeast | ok |
| sensing is later at 358 K than at 300 K by | 364.293 ps | 1 | AtLeast | ok |
| sensing is later at 0.95 V than at 1 V by | 386.817 ps | 1 | AtLeast | ok |
| every address leads to one place and back | 1 yes | 1 | Within: 0.0 | ok |
| a legal sequence is accepted | 1 yes | 1 | Within: 0.0 | ok |
| reading before tRCD is refused, and the rule is named | 1 yes | 1 | Within: 0.0 | ok |
| closing before tRAS is refused, and the rule is named | 1 yes | 1 | Within: 0.0 | ok |
| opening before tRP is refused, and the rule is named | 1 yes | 1 | Within: 0.0 | ok |
| reading a closed bank is refused, and the rule is named | 1 yes | 1 | Within: 0.0 | ok |
| opening an open bank is refused, and the rule is named | 1 yes | 1 | Within: 0.0 | ok |
| bytes routed to eight cells and back unchanged | 4 1 | 4 | Within: 0.0 | ok |
| weakest cell after the reads, from the middle | 0.499975 V | 0.45 | AtLeast | ok |
| capacitance of the modelled solids | 25 fF | 25 | Within: 0.01 | ok |
| each net is one touching piece | 1 yes | 1 | Within: 0.0 | ok |
| no two nets touch | 1 yes | 1 | Within: 0.0 | ok |
| the channel joins source and drain under the gate oxide | 1 yes | 1 | Within: 0.0 | ok |
| word and bit lines cross and run on into the next cells | 1 yes | 1 | Within: 0.0 | ok |
| nothing reaches into the neighbour's area | 1 yes | 1 | Within: 0.0 | ok |

## E03, board: 50 of 50

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| board width | 120 mm | 120 | Within: 1e-09 | ok |
| board height | 40 mm | 40 | Within: 1e-09 | ok |
| thickness with both masks | 1.58 mm | 1.58 | Within: 1e-09 | ok |
| board: holes missing from either file | 0 1 | 0 | Within: 0.0 | ok |
| board: largest offset between matched holes | 0 um | 0.1 | AtMost | ok |
| board: nets that touch each other | 0 1 | 0 | Within: 0.0 | ok |
| board: nets in more than one piece | 0 1 | 0 | Within: 0.0 | ok |
| board: separate pieces of copper | 3 1 | 3 | Within: 0.0 | ok |
| board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast | ok |
| board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast | ok |
| slotted board: holes missing from either file | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: largest offset between matched holes | 0 um | 0.1 | AtMost | ok |
| slotted board: nets that touch each other | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: nets in more than one piece | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: separate pieces of copper | 3 1 | 3 | Within: 0.0 | ok |
| slotted board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast | ok |
| slotted board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast | ok |
| a missing barrel at the connector shows as an open net | 1 yes | 1 | Within: 0.0 | ok |
| a hole drilled too wide shows as a short | 1 yes | 1 | Within: 0.0 | ok |
| contacts from pads to die that meet, net by net | 32 1 | 32 | Within: 0.0 | ok |
| largest offset between a ball and its pad | 0 um | 0.001 | AtMost | ok |
| a package turned by half a turn misses by | 3394.11 um | 1000 | AtLeast | ok |
| a cell's position after a trip through the board frame | 1.4837e-09 nm | 1e-06 | AtMost | ok |
| impedance from the cross-section | 49.9226 ohm | 50 | Within: 0.5 | ok |
| effective permittivity | 3.0001 1 | 3 | Within: 0.03 | ok |
| impedance moves when the grid is halved | 0.0228942 ohm | 0.25 | AtMost | ok |
| line length | 100 mm | 100 | Within: 1e-06 | ok |
| delay of the 100 mm line | 577.759 ps | 578 | Within: 5.78 | ok |
| the return plane runs under the whole line | 1 yes | 1 | Within: 0.0 | ok |
| matched line: largest reflection | 0.38749 mV | 5 | AtMost | ok |
| slot under the line | 9.999 mm | 10 | Within: 0.01 | ok |
| slot: impedance of that section | 119.412 ohm | 119.83 | Within: 1.2 | ok |
| slot: height of the echo at the near end | 0.704797 V | 0.704797 | Within: 0.005 | ok |
| slot: when the echo comes back | 519.984 ps | 519.983 | Within: 3.0 | ok |
| barrel of the connector pin, 1.27 mm | 0.210517 mohm | 0.210517 | Within: 1e-06 | ok |
| barrel of one memory via, 1.27 mm | 1.23971 mohm | 1.23973 | Within: 0.001 | ok |
| supply path resistance moves when the grid is halved | 0.0166613 % | 1 | AtMost | ok |
| heat in the copper at 1 A against volts x amperes | 2.6098 mW | 2.6098 | Within: 2.6098042784435205e-06 | ok |
| loss of voltage at 1 A, both directions | 2.6098 mV | 10 | AtMost | ok |
| the supply network never gives out energy | 9.29221e-07 S | 0 | AtLeast | ok |
| a network with a negative resistance is caught | 1 yes | 1 | Within: 0.0 | ok |
| In1.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 | ok |
| In2.Cu: area of the VDD plane | 3004.98 mm2 | 3004.98 | Within: 0.001 | ok |
| B.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 | ok |
| heat that reaches the air | 1 W | 1 | Within: 1e-06 | ok |
| die: rise per watt | 85.9302 K | 85.266 | Within: 1.7053209569878416 | ok |
| package: rise per watt | 69.1472 K | 68.3619 | Within: 1.3672375473918161 | ok |
| board at the pads: rise per watt | 19.2469 K | 19.3032 | Within: 0.3860635377173487 | ok |
| six bodies against the field they came from | 1.1968e-10 1 | 1e-09 | AtMost | ok |
| six bodies against another field, 25 W/m2K, die | 0.00159969 1 | 0.02 | AtMost | ok |

## E08, board-read-01: 37 of 37

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| stored board numbers against fresh fields | 0 1 | 1e-09 | AtMost | ok |
| five parts: pad voltage off by | 0.0254608 mV | 1 | AtMost | ok |
| five parts: die supply off by | 0.0104668 mV | 1 | AtMost | ok |
| five parts: cell voltage off by | 0.00183299 mV | 1 | AtMost | ok |
| five parts: sensed or restored late by | 0.0100574 ps | 5 | AtMost | ok |
| five parts: joules off by, of one cycle | 2.14107e-07 1 | 0.0001 | AtMost | ok |
| largest interface residual over its limit | 1 1 | 1 | AtMost | ok |
| largest step error over its limit | 0.959336 1 | 1 | AtMost | ok |
| one window against two halves, over its limit | 0.997419 1 | 1 | AtMost | ok |
| one read out of balance, of joules exchanged | 3.04762e-07 1 | 0.001 | AtMost | ok |
| 900 s out of balance, of joules exchanged | 5.01462e-05 1 | 0.001 | AtMost | ok |
| half the step moves the pad voltage by | 0.00971089 mV | 1 | AtMost | ok |
| half the step moves sensing or restoring by | 0.0581437 ps | 5 | AtMost | ok |
| half the step moves the joules by | 7.8082e-07 1 | 0.001 | AtMost | ok |
| the same bits at 900 s as at 0 s | 1 yes | 1 | Within: 0.0 | ok |
| cycle model on cycles it never saw, of one cycle | 7.15361e-05 1 | 0.0001 | AtMost | ok |
| no answer outside the model's range | 1 yes | 1 | Within: 0.0 | ok |
| hot air: cycle models solved on the way | 4 1 | 2 | AtLeast | ok |
| six cycles in a row against the steady one | 0.000317803 1 | 0.001 | AtMost | ok |
| cycle model against 80 solved cycles, of the rise | 0.000665681 1 | 0.01 | AtMost | ok |
| which warmed the die by | 8.21392 K | 5 | AtLeast | ok |
| 40 cycles against 80: error larger by | 1.62243 1 | 2 | Within: 0.4 | ok |
| temperatures after 900 s off by | 1.42358e-06 K | 0.002 | AtMost | ok |
| temperatures after 3000 s off by | 1.38803e-06 K | 0.002 | AtMost | ok |
| insulated: temperatures off by | 5.21667e-05 K | 0.002 | AtMost | ok |
| insulated: warmth gained against heat put in | 0.000232926 1 | 0.001 | AtMost | ok |
| insulated: heat given to the air | 0 J | 0 | AtMost | ok |
| every read returned what was stored | 1 yes | 1 | Within: 0.0 | ok |
| more cooling: die cooler by | 1.41697 K | 1 | AtLeast | ok |
| more cooling: margin after 64 ms higher by | 0.10036 mV | 0.01 | AtLeast | ok |
| more cooling: a one holds longer by | 0.179032 s | 0.1 | AtLeast | ok |
| cooling set back gives the base run again | 1 yes | 1 | Within: 0.0 | ok |
| with feedback the energy per read changes by | 0.0632031 1 | 0.01 | AtLeast | ok |
| with feedback sensing moves by | 84.5941 ps | 5 | AtLeast | ok |
| without feedback the circuit never changes | 1 yes | 1 | Within: 0.0 | ok |
| without feedback the die ends cooler by | 0.843208 K | 0.02 | AtLeast | ok |
| runs with another workload are told apart | 1 yes | 1 | Within: 0.0 | ok |

## E05, optics: 42 of 42

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| noise of the reference itself | 0.00485461  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0062722  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00919843  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.9999  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over Mitsuba | 0.999979  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00264139  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00315938  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00425268  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999997  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00469866  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0111252  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0150078  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999898  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00406214  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0055739  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00662867  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00006  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00451841  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00739173  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0109008  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999988  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over Mitsuba | 1.00425  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00480306  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00801797  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0117637  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999999  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00379355  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00731373  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0131309  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999976  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00404675  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00634148  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0100019  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00001  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00384293  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00686326  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0119831  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00008  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00138941  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00872163  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00969581  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999996  | 1 | Within: 0.002 | ok |

## E05, look: 86 of 86

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| volume of the balls | 0.570723 mm3 | 0.570723 | Within: 1e-09 | ok |
| light in a closed hole under a sky of 1, on the graphics card | 2.52984e-06  | 0.0001 | AtMost | ok |
| brightness of a flat face at 0 to 80 degrees, against its formula | 0.000536803  | 0.02 | AtMost | ok |
| glow of an edge, against the sum over a quarter space | 0.00398525  | 0.02 | AtMost | ok |
| shadow beside a wall, against the view factor of a strip | 0.0151796  | 0.02 | AtMost | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00123527 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0108281  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999787  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000808359 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.010147  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.99996  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 2.77778e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00147682 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00892014  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00049  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 2.08333e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00170246 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00959777  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00022  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000221213 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00968934  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999371  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00107095 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0102997  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.9999  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 0.000368056  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000150914 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0105737  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.998418  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00119538 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0101806  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00005  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000870765 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0110234  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999727  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 6.94444e-06  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00123527 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00865289  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999612  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 6.94444e-06  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 2.77778e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00420951 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0108345  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999971  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 4.86111e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00129976 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0100661  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00041  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 6.94444e-06  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 2.77778e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00214358 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0113344  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999728  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000221213 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00957704  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999677  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00146285 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00941361  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999172  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0.000104167  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000134306 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00966979  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00029  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 1 nm from its place in the plain solids | 6.94444e-06  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0.000666667  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000145781 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0105061  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00019  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 1 nm from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 2.77778e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000970971 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0120145  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999207  | 1 | Within: 0.005 | ok |

## E05, motion: 45 of 45

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| luminance in motion over that at rest | 0.987275  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00948499  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00242  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 2.23705 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.63969 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.9943  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00943487  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00176  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 2.94803 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.903297 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.995859  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0106056  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00005  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 2.60345 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.17888 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.998373  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00483826  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.985209  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.92651 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.27039 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.9995  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00858312  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.990285  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 2.75886 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.973313 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.993283  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0186802  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.997785  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 4.16085 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.63172 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00002  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00258609  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.0069  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.481649 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.537567 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.987957  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00330275  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.994784  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 2.82152 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.308308 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00149  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00807011  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.01235  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.464949 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.89006 L* | 5 | AtMost | ok |

## E06, trips: 28 of 28

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| drift of the picked point, back outside | 4.35579e-05 px | 0.5 | AtMost | ok |
| drift of the picked point, at the nearest place | 4.35576e-05 px | 0.5 | AtMost | ok |
| bookmark against the view it was made from | 0 px | 0 | AtMost | ok |
| trips that ended on another part | 0  | 0 | Within: 0.0 | ok |
| trips where the part under the pointer changed on the way in | 0  | 0 | Within: 0.0 | ok |
| trips that did not reach the registered cell | 0  | 0 | Within: 0.0 | ok |
| times a value of the run changed | 0  | 0 | Within: 0.0 | ok |
| trips with a brick that is not the state's own | 0  | 0 | Within: 0.0 | ok |
| trips on which the eye went inside the plated hole | 50  | 50 | AtLeast | ok |
| growth of the process from trip 10 to trip 100 | -68.1562 MB | 64 | AtMost | ok |
| the run on disk is still the same | 1 yes | 1 | Within: 0.0 | ok |
| requests given up when the eye left | 11  | 1 | AtLeast | ok |
| given up bricks that were kept | 0  | 0 | Within: 0.0 | ok |
| the same bricks come when the eye returns | 1 yes | 1 | Within: 0.0 | ok |
| bricks evicted under a budget of 512 KiB | 11794  | 1 | AtLeast | ok |
| most bytes held under that budget | 512 KiB | 528 | AtMost | ok |
| frames without any state to show | 0  | 0 | Within: 0.0 | ok |
| evicted bricks come back the same | 1 yes | 1 | Within: 0.0 | ok |
| values after eviction | 1 yes | 1 | Within: 0.0 | ok |
| a view written down and read again | 1 yes | 1 | Within: 0.0 | ok |
| resize: drift of the focus from the middle | 0 px | 0.5 | AtMost | ok |
| resize: pixels out of square | 2.22045e-16  | 1e-09 | AtMost | ok |
| resize: sizes that lost the picture or the cell | 0  | 0 | Within: 0.0 | ok |
| changes of level that were looked at | 3  | 3 | AtLeast | ok |
| jump of luminance where the level of detail changes | 6.40112e-05  | 0.02 | AtMost | ok |
| the same in the worst of all blocks of 20x20 pixels | 0.000285267  | 0.02 | AtMost | ok |
| control: the worst block when levels do not blend | 0.0546981  | 0.02 | AtLeast | ok |
| the picture says that voltage is painted on | 1 yes | 1 | Within: 0.0 | ok |

## E09, journey: 33 of 33

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| turn of the key lamp by its slider | 2.0236 rad | 0.5 | AtLeast | ok |
| share of the picture that the lamp changed | 0.611867  | 0.02 | AtLeast | ok |
| the lamp changed no value of the run | 1 yes | 1 | Within: 0.0 | ok |
| a click on the board picks the supply pad | 1 yes | 1 | Within: 0.0 | ok |
| supply on the card against the record | 1026.5 mV | 1026.53 | Within: 0.05 | ok |
| the wheel takes the eye into the plated hole | 1 yes | 1 | Within: 0.0 | ok |
| the net leads from the pad to the package contact | 1 yes | 1 | Within: 0.0 | ok |
| tilt of the eye after a drag to below | 2.34 rad | 1.75 | AtLeast | ok |
| the return plane is seen from under the board | 1 yes | 1 | Within: 0.0 | ok |
| a click picks the registered cell | 1 yes | 1 | Within: 0.0 | ok |
| play and pause | 1 yes | 1 | Within: 0.0 | ok |
| single steps land on accepted steps of the solver | 1 yes | 1 | Within: 0.0 | ok |
| cell voltage on the card against the record | 620.9 mV | 620.913 | Within: 0.05 | ok |
| bit line voltage on the card against the record | 698.4 mV | 698.435 | Within: 0.05 | ok |
| a click on the waveform moves the playhead | 1 yes | 1 | Within: 0.0 | ok |
| slow motion against what the time bar says | 1.15463e-13  | 1e-06 | AtMost | ok |
| seeking back shows the recorded state again | 1 yes | 1 | Within: 0.0 | ok |
| a part of the read repeats | 1 yes | 1 | Within: 0.0 | ok |
| the quarter of an hour plays to its end | 1 yes | 1 | Within: 0.0 | ok |
| die at the end against the record | 314.018 K | 314.018 | Within: 1e-09 | ok |
| the picture says that temperature is painted on | 1 yes | 1 | Within: 0.0 | ok |
| a branch is solved beside the interface | 1 yes | 1 | Within: 0.0 | ok |
| only the cooling differs | 1 yes | 1 | Within: 0.0 | ok |
| both runs repeat the same reads | 1 yes | 1 | Within: 0.0 | ok |
| cooling of the branch | 25 W/m2K | 25 | Within: 0.0 | ok |
| both are seen from the same place at the same instant | 1 yes | 1 | Within: 0.0 | ok |
| the table and the two places give the same numbers | 1 yes | 1 | Within: 0.0 | ok |
| die cooler in the branch | 1.41697 K | 1 | AtLeast | ok |
| margin after 64 ms, larger in the branch | 0.100358 mV | 0.01 | AtLeast | ok |
| the export says what its picture shows | 1 yes | 1 | Within: 0.0 | ok |
| the exported picture is whole | 1 yes | 1 | Within: 0.0 | ok |
| a section opens, moves and closes | 1 yes | 1 | Within: 0.0 | ok |
| every panel fits the window and leaves the header free, at three sizes | 1 yes | 1 | Within: 0.0 | ok |

Worked out again from value and rule by this script: 429 of 429 gates hold.
