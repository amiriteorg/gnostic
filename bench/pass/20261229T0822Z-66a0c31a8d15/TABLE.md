# Every gate on source `66a0c31a8d15`

Started 2026-12-29T08:22:41Z, ended 2026-12-29T08:27:28Z. macos aarch64 Apple M5 Pro 27.2.1.
Full source digest: `66a0c31a8d156c817bc708eaeff78b14a93078853c2bcddf4565302f8c7a0f7e`. The digest covers every .rs, .toml, .json and .wgsl file of the programs.

| Ticket | Check | Result | Gates | Time | Log |
|---|---|---|---|---|---|
| E01 | audit | passed | 20 of 20 | 0 s | [log](log/audit.txt) |
| E02 | format | passed |  | 0 s | [log](log/format.txt) |
| E02 | lint | passed |  | 3 s | [log](log/lint.txt) |
| E02 | lint-web | passed |  | 0 s | [log](log/lint-web.txt) |
| E02 | tests | passed | 108 of 108 | 74 s | [log](log/tests.txt) |
| E04 | r01 | passed | 39 of 39 | 0 s | [log](log/r01.txt) |
| E04 | precice | passed |  | 3 s | [log](log/precice.txt) |
| E04 | r01-table | passed | 22 of 22 | 0 s | [log](log/r01-table.txt) |
| E07 | line | passed | 21 of 21 | 2 s | [log](log/line.txt) |
| E07 | dram | passed | 48 of 48 | 3 s | [log](log/dram.txt) |
| E07 | r04 | passed | 67 of 67 | 13 s | [log](log/r04.txt) |
| E03 | board | passed | 50 of 50 | 28 s | [log](log/board.txt) |
| E03 | copper | passed |  | 3 s | [log](log/copper.txt) |
| E03 | section | passed |  | 0 s | [log](log/section.txt) |
| E08 | board-read-01 | passed | 37 of 37 | 39 s | [log](log/board-read-01.txt) |
| E08 | run | passed |  | 3 s | [log](log/run.txt) |
| E08 | branch | passed |  | 3 s | [log](log/branch.txt) |
| E08 | compare | passed |  | 0 s | [log](log/compare.txt) |
| E08 | field | passed |  | 39 s | [log](log/field.txt) |
| E05 | optics | passed | 22 of 22 | 31 s | [log](log/optics.txt) |
| E05 | look | FAILED | 28 of 29 | 43 s | [log](log/look.txt) |

Not run, and why: Xyce (no build for Apple Silicon inside the tool limit), pbrt-v4, KiCad itself, continuous
integration on other systems, the Linux host and the RTX laptop named in 13C.

## E04, r01: 39 of 39

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| monolithic: largest temperature error | 4.04803e-07 K | 1e-06 | AtMost |  |
| monolithic against the closed form at 20 s | 6.82121e-13 K | 1e-09 | AtMost |  |
| partitioned, 100 ms windows: largest temperature error | 2.86274e-07 K | 1e-05 | AtMost |  |
| partitioned, 100 ms windows: error falls with the window | 1.18529e-07 K | 1.79769e+308 | AtMost |  |
| partitioned, 100 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 |  |
| partitioned, 100 ms windows: energy out of balance | 1.27898e-12 J | 0.213649 | AtMost |  |
| partitioned, 50 ms windows: largest temperature error | 3.75172e-07 K | 1e-05 | AtMost |  |
| partitioned, 50 ms windows: error falls with the window | 2.96303e-08 K | 1.18529e-07 | AtMost |  |
| partitioned, 50 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 |  |
| partitioned, 50 ms windows: energy out of balance | 3.9222e-12 J | 0.213649 | AtMost |  |
| partitioned, 25 ms windows: largest temperature error | 3.97395e-07 K | 1e-05 | AtMost |  |
| partitioned, 25 ms windows: error falls with the window | 7.40715e-09 K | 2.96303e-08 | AtMost |  |
| partitioned, 25 ms windows: supply work | 213.649 J | 213.649 | Within: 0.0021364858917105652 |  |
| partitioned, 25 ms windows: energy out of balance | 8.6402e-12 J | 0.213649 | AtMost |  |
| windows rejected when one is forced at 1 s | 1 1 | 1 | Within: 0.0 |  |
| history after the forced rejection is identical | 1 yes | 1 | Within: 0.0 |  |
| power feedback has the right direction | 1 yes | 1 | Within: 0.0 |  |
| frozen feedback at 20 s | 319.865 K | 319.865 | Within: 1e-05 |  |
| frozen feedback tends to 320 K (at 100 s) | 320 K | 320 | Within: 1e-05 |  |
| active feedback differs from the frozen control | 1.65537 K | 1 | AtLeast |  |
| monolithic: largest temperature error | 3.85204e-07 K | 1e-06 | AtMost |  |
| partitioned, 100 ms windows: largest temperature error | 4.33173e-07 K | 1e-05 | AtMost |  |
| partitioned, 100 ms windows: error falls with the window | 1.06916e-07 K | 1.79769e+308 | AtMost |  |
| partitioned, 100 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 |  |
| partitioned, 100 ms windows: energy out of balance | 7.95808e-13 J | 0.188624 | AtMost |  |
| partitioned, 50 ms windows: largest temperature error | 3.87035e-07 K | 1e-05 | AtMost |  |
| partitioned, 50 ms windows: error falls with the window | 2.67298e-08 K | 1.06916e-07 | AtMost |  |
| partitioned, 50 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 |  |
| partitioned, 50 ms windows: energy out of balance | 2.84217e-12 J | 0.188624 | AtMost |  |
| partitioned, 25 ms windows: largest temperature error | 3.85668e-07 K | 1e-05 | AtMost |  |
| partitioned, 25 ms windows: error falls with the window | 6.68263e-09 K | 2.67298e-08 | AtMost |  |
| partitioned, 25 ms windows: supply work | 188.624 J | 188.624 | Within: 0.0018862354425349648 |  |
| partitioned, 25 ms windows: energy out of balance | 2.64322e-12 J | 0.188624 | AtMost |  |
| windows rejected when one is forced at 1 s | 1 1 | 1 | Within: 0.0 |  |
| history after the forced rejection is identical | 1 yes | 1 | Within: 0.0 |  |
| power feedback has the right direction | 1 yes | 1 | Within: 0.0 |  |
| frozen feedback at 20 s | 319.865 K | 319.865 | Within: 1e-05 |  |
| frozen feedback tends to 320 K (at 100 s) | 320 K | 320 | Within: 1e-05 |  |
| active feedback differs from the frozen control | 1.33946 K | 1 | AtLeast |  |

## E07, line: 21 of 21

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| matched: first arrival at the far end | 577.75 ps | 577.75 | Within: 5.777499604639411 |  |
| matched: arrival against the docket's 578 ps | 577.75 ps | 578 | Within: 1.0 |  |
| matched: far end level | 0.5 V | 0.5 | Within: 1e-06 |  |
| matched: reflection | 0 1 | 0 | Within: 1e-09 |  |
| open end: reflection | 1 1 | 1 | Within: 1e-09 |  |
| shorted end: reflection | -1 1 | -1 | Within: 1e-09 |  |
| 100 ohm end: reflection | 0.333333 1 | 0.333333 | Within: 1e-09 |  |
| open end: energy out of balance | 0.000364737 pJ | 0.0115382 | AtMost |  |
| impedance from the radii | 50 ohm | 50 | Within: 1e-09 |  |
| delay of 100 mm from the radii | 577.75 ps | 577.75 | Within: 1e-06 |  |
| power through the cross-section | 0.005 W | 0.005 | Within: 5e-09 |  |
| copper skin depth at 1 GHz | 2.08981 um | 2.09 | Within: 0.005 |  |
| skin depth from the diffusion equation | 2.08965 um | 2.08981 | Within: 0.0209 |  |
| leak only: error falls when the cells are halved | 5.02229 1 | 3 | AtLeast |  |
| with skin effect: error falls when the cells are halved | 2.82206 1 | 2.82843 | Within: 0.3 |  |
| lossy line at 0.5 GHz: attenuation | 0.0822283 Np/m | 0.0821258 | Within: 0.0008212584042332176 |  |
| lossy line at 0.5 GHz: delay | 5.7921 ns/m | 5.79209 | Within: 0.05792092359433981 |  |
| lossy line at 1 GHz: attenuation | 0.101258 Np/m | 0.101111 | Within: 0.001011112747674886 |  |
| lossy line at 1 GHz: delay | 5.78783 ns/m | 5.78782 | Within: 0.057878232737557725 |  |
| lossy line at 2 GHz: attenuation | 0.128191 Np/m | 0.12798 | Within: 0.0012797977875640184 |  |
| lossy line at 2 GHz: delay | 5.78481 ns/m | 5.7848 | Within: 0.057848018722493 |  |

## E07, dram: 48 of 48

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| stored 1: bit line | 0.54545 V | 0.54545 | Within: 0.0001 |  |
| stored 1: cell | 0.545451 V | 0.54545 | Within: 0.0001 |  |
| stored 1: charge | 149.999 fC | 150 | Within: 0.15 |  |
| stored 1: heat in the access device | 2.84091 fJ | 2.84091 | Within: 0.02840909090909091 |  |
| stored 0: bit line | 0.454552 V | 0.45455 | Within: 0.0001 |  |
| stored 0: cell | 0.454551 V | 0.45455 | Within: 0.0001 |  |
| stored 0: charge | 125.002 fC | 125 | Within: 0.125 |  |
| stored 0: heat in the access device | 2.84091 fJ | 2.84091 | Within: 0.02840909090909091 |  |
| stored 1: the same bit comes back | 1 yes | 1 | Within: 0.0 |  |
| stored 1: pair apart before the amplifiers | 45.4243 mV | 45.4545 | Within: 0.1 |  |
| stored 1: cell restored after | 12.8824 ns | 32 | AtMost |  |
| stored 1: cell away from its rail when closed | 0.00565214 mV | 50 | AtMost |  |
| stored 1: cell drift over three reads | 9.3201e-09 mV | 1 | AtMost |  |
| stored 1: energy out of balance | 3.65002e-06 fJ | 0.474346 | AtMost |  |
| stored 1: restore time moves when the step is halved | 0.0122146 ps | 128.823 | AtMost |  |
| stored 0: the same bit comes back | 1 yes | 1 | Within: 0.0 |  |
| stored 0: pair apart before the amplifiers | -45.4462 mV | -45.4545 | Within: 0.1 |  |
| stored 0: cell restored after | 10.5971 ns | 32 | AtMost |  |
| stored 0: cell away from its rail when closed | 0.00259356 mV | 50 | AtMost |  |
| stored 0: cell drift over three reads | 2.33019e-15 mV | 1 | AtMost |  |
| stored 0: energy out of balance | 3.08163e-06 fJ | 0.476247 | AtMost |  |
| stored 0: restore time moves when the step is halved | 0.0116201 ps | 105.971 | AtMost |  |
| without restore: margin of a second read | 4.13042 mV | 4.13223 | Within: 0.1 |  |
| drop in 64 ms at 358 K, junction only | 0.199683 V | 0.199683 | Within: 0.00019968340600661175 |  |
| holding time for 10 K less | 2 1 | 2 | Within: 0.02 |  |
| margin falls with every delay from 0 to 128 ms | 1 yes | 1 | Within: 0.0 |  |
| a one survives 64 ms at 358 K with 10 mV of mismatch | 1 yes | 1 | Within: 0.0 |  |
| 10 mV mismatch: a one is lost below | 0.555115 V | 0.61 | AtMost |  |
| 10 mV mismatch: higher than without mismatch by | 67.8406 mV | 11 | AtLeast |  |
| small mismatch: 2 mV moves it twice as far as 1 mV | 2.00225 1 | 2 | Within: 0.1 |  |
| delay at which the one is lost, 358 K | 142.589 ms | 64 | AtLeast |  |
| sensing is later at 358 K than at 300 K by | 364.293 ps | 1 | AtLeast |  |
| sensing is later at 0.95 V than at 1 V by | 386.817 ps | 1 | AtLeast |  |
| every address leads to one place and back | 1 yes | 1 | Within: 0.0 |  |
| a legal sequence is accepted | 1 yes | 1 | Within: 0.0 |  |
| reading before tRCD is refused, and the rule is named | 1 yes | 1 | Within: 0.0 |  |
| closing before tRAS is refused, and the rule is named | 1 yes | 1 | Within: 0.0 |  |
| opening before tRP is refused, and the rule is named | 1 yes | 1 | Within: 0.0 |  |
| reading a closed bank is refused, and the rule is named | 1 yes | 1 | Within: 0.0 |  |
| opening an open bank is refused, and the rule is named | 1 yes | 1 | Within: 0.0 |  |
| bytes routed to eight cells and back unchanged | 4 1 | 4 | Within: 0.0 |  |
| weakest cell after the reads, from the middle | 0.499975 V | 0.45 | AtLeast |  |
| capacitance of the modelled solids | 25 fF | 25 | Within: 0.01 |  |
| each net is one touching piece | 1 yes | 1 | Within: 0.0 |  |
| no two nets touch | 1 yes | 1 | Within: 0.0 |  |
| the channel joins source and drain under the gate oxide | 1 yes | 1 | Within: 0.0 |  |
| word and bit lines cross and run on into the next cells | 1 yes | 1 | Within: 0.0 |  |
| nothing reaches into the neighbour's area | 1 yes | 1 | Within: 0.0 |  |

## E03, board: 50 of 50

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| board width | 120 mm | 120 | Within: 1e-09 |  |
| board height | 40 mm | 40 | Within: 1e-09 |  |
| thickness with both masks | 1.58 mm | 1.58 | Within: 1e-09 |  |
| board: holes missing from either file | 0 1 | 0 | Within: 0.0 |  |
| board: largest offset between matched holes | 0 um | 0.1 | AtMost |  |
| board: nets that touch each other | 0 1 | 0 | Within: 0.0 |  |
| board: nets in more than one piece | 0 1 | 0 | Within: 0.0 |  |
| board: separate pieces of copper | 3 1 | 3 | Within: 0.0 |  |
| board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast |  |
| board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast |  |
| slotted board: holes missing from either file | 0 1 | 0 | Within: 0.0 |  |
| slotted board: largest offset between matched holes | 0 um | 0.1 | AtMost |  |
| slotted board: nets that touch each other | 0 1 | 0 | Within: 0.0 |  |
| slotted board: nets in more than one piece | 0 1 | 0 | Within: 0.0 |  |
| slotted board: separate pieces of copper | 3 1 | 3 | Within: 0.0 |  |
| slotted board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast |  |
| slotted board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast |  |
| a missing barrel at the connector shows as an open net | 1 yes | 1 | Within: 0.0 |  |
| a hole drilled too wide shows as a short | 1 yes | 1 | Within: 0.0 |  |
| contacts from pads to die that meet, net by net | 32 1 | 32 | Within: 0.0 |  |
| largest offset between a ball and its pad | 0 um | 0.001 | AtMost |  |
| a package turned by half a turn misses by | 3394.11 um | 1000 | AtLeast |  |
| a cell's position after a trip through the board frame | 1.4837e-09 nm | 1e-06 | AtMost |  |
| impedance from the cross-section | 49.9226 ohm | 50 | Within: 0.5 |  |
| effective permittivity | 3.0001 1 | 3 | Within: 0.03 |  |
| impedance moves when the grid is halved | 0.0228942 ohm | 0.25 | AtMost |  |
| line length | 100 mm | 100 | Within: 1e-06 |  |
| delay of the 100 mm line | 577.759 ps | 578 | Within: 5.78 |  |
| the return plane runs under the whole line | 1 yes | 1 | Within: 0.0 |  |
| matched line: largest reflection | 0.38749 mV | 5 | AtMost |  |
| slot under the line | 9.999 mm | 10 | Within: 0.01 |  |
| slot: impedance of that section | 119.412 ohm | 119.83 | Within: 1.2 |  |
| slot: height of the echo at the near end | 0.704797 V | 0.704797 | Within: 0.005 |  |
| slot: when the echo comes back | 519.984 ps | 519.983 | Within: 3.0 |  |
| barrel of the connector pin, 1.27 mm | 0.210517 mohm | 0.210517 | Within: 1e-06 |  |
| barrel of one memory via, 1.27 mm | 1.23971 mohm | 1.23973 | Within: 0.001 |  |
| supply path resistance moves when the grid is halved | 0.0166613 % | 1 | AtMost |  |
| heat in the copper at 1 A against volts x amperes | 2.6098 mW | 2.6098 | Within: 2.6098042784435205e-06 |  |
| loss of voltage at 1 A, both directions | 2.6098 mV | 10 | AtMost |  |
| the supply network never gives out energy | 9.29221e-07 S | 0 | AtLeast |  |
| a network with a negative resistance is caught | 1 yes | 1 | Within: 0.0 |  |
| In1.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 |  |
| In2.Cu: area of the VDD plane | 3004.98 mm2 | 3004.98 | Within: 0.001 |  |
| B.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 |  |
| heat that reaches the air | 1 W | 1 | Within: 1e-06 |  |
| die: rise per watt | 85.9302 K | 85.266 | Within: 1.7053209569878416 |  |
| package: rise per watt | 69.1472 K | 68.3619 | Within: 1.3672375473918161 |  |
| board at the pads: rise per watt | 19.2469 K | 19.3032 | Within: 0.3860635377173487 |  |
| six bodies against the field they came from | 1.1968e-10 1 | 1e-09 | AtMost |  |
| six bodies against another field, 25 W/m2K, die | 0.00159969 1 | 0.02 | AtMost |  |

## E08, board-read-01: 37 of 37

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| stored board numbers against fresh fields | 0 1 | 1e-09 | AtMost |  |
| five parts: pad voltage off by | 0.0254608 mV | 1 | AtMost |  |
| five parts: die supply off by | 0.0104668 mV | 1 | AtMost |  |
| five parts: cell voltage off by | 0.00183299 mV | 1 | AtMost |  |
| five parts: sensed or restored late by | 0.0100574 ps | 5 | AtMost |  |
| five parts: joules off by, of one cycle | 2.14107e-07 1 | 0.0001 | AtMost |  |
| largest interface residual over its limit | 1 1 | 1 | AtMost |  |
| largest step error over its limit | 0.959336 1 | 1 | AtMost |  |
| one window against two halves, over its limit | 0.997419 1 | 1 | AtMost |  |
| one read out of balance, of joules exchanged | 3.04762e-07 1 | 0.001 | AtMost |  |
| 900 s out of balance, of joules exchanged | 5.01462e-05 1 | 0.001 | AtMost |  |
| half the step moves the pad voltage by | 0.00971089 mV | 1 | AtMost |  |
| half the step moves sensing or restoring by | 0.0581437 ps | 5 | AtMost |  |
| half the step moves the joules by | 7.8082e-07 1 | 0.001 | AtMost |  |
| the same bits at 900 s as at 0 s | 1 yes | 1 | Within: 0.0 |  |
| cycle model on cycles it never saw, of one cycle | 7.15361e-05 1 | 0.0001 | AtMost |  |
| no answer outside the model's range | 1 yes | 1 | Within: 0.0 |  |
| hot air: cycle models solved on the way | 4 1 | 2 | AtLeast |  |
| six cycles in a row against the steady one | 0.000317803 1 | 0.001 | AtMost |  |
| cycle model against 80 solved cycles, of the rise | 0.000665681 1 | 0.01 | AtMost |  |
| which warmed the die by | 8.21392 K | 5 | AtLeast |  |
| 40 cycles against 80: error larger by | 1.62243 1 | 2 | Within: 0.4 |  |
| temperatures after 900 s off by | 1.42358e-06 K | 0.002 | AtMost |  |
| temperatures after 3000 s off by | 1.38803e-06 K | 0.002 | AtMost |  |
| insulated: temperatures off by | 5.21667e-05 K | 0.002 | AtMost |  |
| insulated: warmth gained against heat put in | 0.000232926 1 | 0.001 | AtMost |  |
| insulated: heat given to the air | 0 J | 0 | AtMost |  |
| every read returned what was stored | 1 yes | 1 | Within: 0.0 |  |
| more cooling: die cooler by | 1.41697 K | 1 | AtLeast |  |
| more cooling: margin after 64 ms higher by | 0.10036 mV | 0.01 | AtLeast |  |
| more cooling: a one holds longer by | 0.179032 s | 0.1 | AtLeast |  |
| cooling set back gives the base run again | 1 yes | 1 | Within: 0.0 |  |
| with feedback the energy per read changes by | 0.0632031 1 | 0.01 | AtLeast |  |
| with feedback sensing moves by | 84.5941 ps | 5 | AtLeast |  |
| without feedback the circuit never changes | 1 yes | 1 | Within: 0.0 |  |
| without feedback the die ends cooler by | 0.843208 K | 0.02 | AtLeast |  |
| runs with another workload are told apart | 1 yes | 1 | Within: 0.0 |  |

## E05, optics: 22 of 22

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| noise of the reference itself | 0.00485461  | 0.005 | AtMost |  |
| GPU tracer against Mitsuba, RMS radiance | 0.00627777  | 0.02 | AtMost |  |
| CPU tracer against Mitsuba, RMS radiance | 0.00919843  | 0.02 | AtMost |  |
| mean radiance, GPU over CPU | 0.999923  | 1 | Within: 0.002 |  |
| saturated highlights, GPU over Mitsuba | 1.00003  | 1 | Within: 0.02 |  |
| noise of the reference itself | 0.00264139  | 0.005 | AtMost |  |
| GPU tracer against Mitsuba, RMS radiance | 0.00314089  | 0.02 | AtMost |  |
| CPU tracer against Mitsuba, RMS radiance | 0.00425268  | 0.02 | AtMost |  |
| mean radiance, GPU over CPU | 1.00001  | 1 | Within: 0.002 |  |
| noise of the reference itself | 0.00469866  | 0.005 | AtMost |  |
| GPU tracer against Mitsuba, RMS radiance | 0.0112403  | 0.02 | AtMost |  |
| CPU tracer against Mitsuba, RMS radiance | 0.0150078  | 0.02 | AtMost |  |
| mean radiance, GPU over CPU | 0.999961  | 1 | Within: 0.002 |  |
| noise of the reference itself | 0.00406214  | 0.005 | AtMost |  |
| GPU tracer against Mitsuba, RMS radiance | 0.00550476  | 0.02 | AtMost |  |
| CPU tracer against Mitsuba, RMS radiance | 0.00662867  | 0.02 | AtMost |  |
| mean radiance, GPU over CPU | 1.00002  | 1 | Within: 0.002 |  |
| noise of the reference itself | 0.00451841  | 0.005 | AtMost |  |
| GPU tracer against Mitsuba, RMS radiance | 0.00779388  | 0.02 | AtMost |  |
| CPU tracer against Mitsuba, RMS radiance | 0.0109008  | 0.02 | AtMost |  |
| mean radiance, GPU over CPU | 1.00002  | 1 | Within: 0.002 |  |
| saturated highlights, GPU over Mitsuba | 1.00723  | 1 | Within: 0.02 |  |

## E05, look: 28 of 29

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| volume of the balls | 0.570723 mm3 | 0.570723 | Within: 1e-09 |  |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost |  |
| largest error in the place of a face | 2.71381 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.018919  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 1.00031  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000150236 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.0111354  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 0.999987  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000216499 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.0106852  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 1.00036  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000221213 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.010832  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 0.99954  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000147385 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.0103303  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 0.999875  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 0.000368056  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000150914 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.0198204  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 0.998163  | 1 | Within: 0.005 |  |
| pixels where screen and reference name different things | 4.86111e-05  | 0.001 | AtMost |  |
| largest error in the place of a face | 0.000202893 px | 0.02 | AtMost |  |
| screen against the double-precision path reference, RMS radiance | 0.0113471  | 0.02 | AtMost |  |
| mean radiance, screen over reference | 0.999519  | 1 | Within: 0.005 |  |
