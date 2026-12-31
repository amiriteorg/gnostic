# Every gate on source `9b0ed0f9fa5a`

Started 2026-12-31T04:36:26Z, ended 2026-12-31T04:48:00Z. macos aarch64 Apple M5 Pro 27.2.1.
Full source digest: `9b0ed0f9fa5a0e603faa887c5192723b3abdf132cc7115ab45a0268c41e22668`. The digest covers every .rs, .toml, .json and .wgsl file of the programs.

| Ticket | Check | Result | Gates | Time | Log |
|---|---|---|---|---|---|
| E01 | audit | passed | 20 of 20 | 0 s | [log](log/audit.txt) |
| E02 | format | passed |  | 1 s | [log](log/format.txt) |
| E02 | lint | passed |  | 4 s | [log](log/lint.txt) |
| E02 | lint-slow-start | passed |  | 1 s | [log](log/lint-slow-start.txt) |
| E02 | lint-web | passed |  | 2 s | [log](log/lint-web.txt) |
| E02 | tests | passed | 187 of 187 | 263 s | [log](log/tests.txt) |
| E04 | r01 | passed | 39 of 39 | 0 s | [log](log/r01.txt) |
| E04 | precice | passed |  | 8 s | [log](log/precice.txt) |
| E04 | r01-table | passed | 22 of 22 | 0 s | [log](log/r01-table.txt) |
| E07 | line | passed | 21 of 21 | 3 s | [log](log/line.txt) |
| E07 | dram | passed | 48 of 48 | 4 s | [log](log/dram.txt) |
| E07 | r04 | passed | 114 of 114 | 29 s | [log](log/r04.txt) |
| E03 | board | passed | 69 of 69 | 204 s | [log](log/board.txt) |
| E03 | copper | passed |  | 0 s | [log](log/copper.txt) |
| E03 | section | passed |  | 2 s | [log](log/section.txt) |
| E03 | supply | passed |  | 99 s | [log](log/supply.txt) |
| E03 | signals-board | passed |  | 8 s | [log](log/signals-board.txt) |
| E03 | signals-board-slot | passed |  | 9 s | [log](log/signals-board-slot.txt) |
| E03 | bit | passed |  | 3 s | [log](log/bit.txt) |
| E08 | board-read-01 | passed | 45 of 45 | 71 s | [log](log/board-read-01.txt) |
| E08 | pad | passed | 6 of 6 | 6 s | [log](log/pad.txt) |
| E08 | run | passed |  | 6 s | [log](log/run.txt) |
| E08 | branch | passed |  | 6 s | [log](log/branch.txt) |
| E08 | compare | passed |  | 1 s | [log](log/compare.txt) |
| E08 | field | passed |  | 201 s | [log](log/field.txt) |
| E05 | optics | passed | 77 of 77 | 197 s | [log](log/optics.txt) |
| E05 | die | passed | 15 of 15 | 11 s | [log](log/die.txt) |
| E05 | look | passed | 110 of 110 | 686 s | [log](log/look.txt) |
| E05 | outline | passed | 42 of 42 | 3 s | [log](log/outline.txt) |
| E05 | motion | passed | 51 of 51 | 420 s | [log](log/motion.txt) |
| E05 | motion-1440x900 | passed | 51 of 51 | 332 s | [log](log/motion-1440x900.txt) |
| E06 | registration | passed | 17 of 17 | 7 s | [log](log/registration.txt) |
| E06 | trips | passed | 28 of 28 | 425 s | [log](log/trips.txt) |
| E09 | journey | passed | 41 of 41 | 191 s | [log](log/journey.txt) |

Not run, and why: KiCad itself, continuous integration on other systems, the Linux host and the RTX laptop named in
13C. Mitsuba, pbrt-v4 and Xyce did not run again: the gates compare with their stored pictures and curves.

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

## E03, board: 69 of 69

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| board width | 120 mm | 120 | Within: 1e-09 | ok |
| board height | 40 mm | 40 | Within: 1e-09 | ok |
| thickness with both masks | 1.58 mm | 1.58 | Within: 1e-09 | ok |
| board: holes missing from either file | 0 1 | 0 | Within: 0.0 | ok |
| board: largest offset between matched holes | 0 um | 0.1 | AtMost | ok |
| board: nets that touch each other | 0 1 | 0 | Within: 0.0 | ok |
| board: nets in more than one piece | 0 1 | 0 | Within: 0.0 | ok |
| board: separate pieces of copper | 26 1 | 26 | Within: 0.0 | ok |
| board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast | ok |
| board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast | ok |
| slotted board: holes missing from either file | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: largest offset between matched holes | 0 um | 0.1 | AtMost | ok |
| slotted board: nets that touch each other | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: nets in more than one piece | 0 1 | 0 | Within: 0.0 | ok |
| slotted board: separate pieces of copper | 26 1 | 26 | Within: 0.0 | ok |
| slotted board: smallest distance between nets | 0.09353 mm | 0.09 | AtLeast | ok |
| slotted board: smallest copper ring around a hole | 0.1 mm | 0.1 | AtLeast | ok |
| a missing barrel at the connector shows as an open net | 1 yes | 1 | Within: 0.0 | ok |
| a hole drilled too wide shows as a short | 1 yes | 1 | Within: 0.0 | ok |
| contacts from pads to die that meet, net by net | 72 1 | 72 | Within: 0.0 | ok |
| largest offset between a ball and its pad | 0 um | 0.001 | AtMost | ok |
| a package turned by half a turn misses by | 5656.85 um | 1000 | AtLeast | ok |
| a cell's position after a trip through the board frame | 3.54368e-09 nm | 1e-06 | AtMost | ok |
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
| traces from a ball to a finger | 20 1 | 20 | Within: 0.0 | ok |
| a trace with a piece missing is refused | 1 yes | 1 | Within: 0.0 | ok |
| length of the longest trace | 64.4482 mm | 64.4482 | Within: 0.001 | ok |
| longest less shortest trace | 1.64459e-05 mm | 0.001 | AtMost | ok |
| share of a trace without the return plane below | 0 1 | 0 | AtMost | ok |
| a trace led over the slot would show | 0.497512 1 | 0.4 | AtLeast | ok |
| 0.374 mm wide: impedance | 49.9226 ohm | 50.01 | Within: 0.5001 | ok |
| 0.374 mm wide: skin effect at 1 GHz | 20.8196 ohm/m | 20.88 | Within: 0.20879999999999999 | ok |
| 0.374 mm wide: share of the field's energy in the dielectric | 0.868725 1 | 0.868667 | Within: 0.008686666666666667 | ok |
| 0.130 mm wide: impedance | 81.0652 ohm | 81.25 | Within: 0.8125 | ok |
| 0.130 mm wide: skin effect at 1 GHz | 40.5457 ohm/m | 40.67 | Within: 0.4067 | ok |
| 0.130 mm wide: share of the field's energy in the dielectric | 0.817794 1 | 0.817333 | Within: 0.008173333333333335 | ok |
| DQ0: delay | 371.692 ps | 371.671 | Within: 3.71671 | ok |
| DQ0: resistance at rest | 90.8661 mohm | 90.866 | Within: 0.90866 | ok |
| DQ0: loss at 1.6 GHz | 0.359771 dB | 0.3599 | Within: 0.003599 | ok |
| barrel of the connector pin, 1.27 mm | 0.210517 mohm | 0.210517 | Within: 1e-06 | ok |
| barrel of one memory via, 1.27 mm | 1.23971 mohm | 1.23973 | Within: 0.001 | ok |
| return path: what the ground area on the top takes off it | 0.0679653 mohm | 0.0676 | Within: 0.001352 | ok |
| VDD: planes and barrels from connector to memory | 1.64638 mohm | 1.6639 | Within: 0.033278 | ok |
| GND: planes and barrels from connector to memory | 0.565398 mohm | 0.5666 | Within: 0.011332 | ok |
| supply path resistance moves when the grid is halved | 0.115229 % | 1 | AtMost | ok |
| heat in the copper at 1 A against volts x amperes | 2.56079 mW | 2.56079 | Within: 2.560785790284774e-06 | ok |
| loss of voltage at 1 A, both directions | 2.56079 mV | 10 | AtMost | ok |
| the supply network never gives out energy | 9.14924e-07 S | 0 | AtLeast | ok |
| a network with a negative resistance is caught | 1 yes | 1 | Within: 0.0 | ok |
| F.Cu: area of the GND plane | 1396.84 mm2 | 1396.84 | Within: 0.001 | ok |
| In1.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 | ok |
| In2.Cu: area of the VDD plane | 2992.49 mm2 | 2992.49 | Within: 0.001 | ok |
| B.Cu: area of the GND plane | 4630.98 mm2 | 4630.98 | Within: 0.001 | ok |
| heat that reaches the air | 1 W | 1 | Within: 1e-06 | ok |
| die: rise per watt | 68.7855 K | 67.4584 | Within: 1.3491681798105708 | ok |
| package: rise per watt | 40.5436 K | 40.1777 | Within: 0.8035530254698925 | ok |
| board at the pads: rise per watt | 18.4646 K | 18.5233 | Within: 0.3704667026549541 | ok |
| six bodies against the field they came from | 4.86538e-10 1 | 1e-09 | AtMost | ok |
| six bodies against another field, 25 W/m2K, die | 0.00272012 1 | 0.02 | AtMost | ok |

## E08, board-read-01: 45 of 45

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| stored board numbers against fresh fields | 0 1 | 1e-09 | AtMost | ok |
| five parts: pad voltage off by | 0.028304 mV | 1 | AtMost | ok |
| five parts: die supply off by | 0.0104298 mV | 1 | AtMost | ok |
| five parts: cell voltage off by | 0.00182189 mV | 1 | AtMost | ok |
| five parts: sensed or restored late by | 0.008312 ps | 5 | AtMost | ok |
| five parts: joules off by, of one cycle | 2.93801e-07 1 | 0.0001 | AtMost | ok |
| largest interface residual over its limit | 1 1 | 1 | AtMost | ok |
| largest step error over its limit | 0.994222 1 | 1 | AtMost | ok |
| one window against two halves, over its limit | 0.977059 1 | 1 | AtMost | ok |
| one read out of balance, of joules exchanged | 3.15779e-07 1 | 0.001 | AtMost | ok |
| 900 s out of balance, of joules exchanged | 4.99513e-05 1 | 0.001 | AtMost | ok |
| half the step moves the pad voltage by | 0.0121955 mV | 1 | AtMost | ok |
| half the step moves sensing or restoring by | 0.0568674 ps | 5 | AtMost | ok |
| half the step moves the joules by | 5.63976e-07 1 | 0.001 | AtMost | ok |
| the same bits at 900 s as at 0 s | 1 yes | 1 | Within: 0.0 | ok |
| cycle model on cycles it never saw, of one cycle | 7.15496e-05 1 | 0.0001 | AtMost | ok |
| no answer outside the model's range | 1 yes | 1 | Within: 0.0 | ok |
| hot air: cycle models solved on the way | 4 1 | 2 | AtLeast | ok |
| six cycles in a row against the steady one | 0.000316829 1 | 0.001 | AtMost | ok |
| cycle model against 80 solved cycles, of the rise | 0.000665522 1 | 0.01 | AtMost | ok |
| which warmed the die by | 8.2026 K | 5 | AtLeast | ok |
| 40 cycles against 80: error larger by | 1.62437 1 | 2 | Within: 0.4 | ok |
| temperatures after 900 s off by | 5.979e-07 K | 0.002 | AtMost | ok |
| temperatures after 3000 s off by | 4.25231e-07 K | 0.002 | AtMost | ok |
| insulated: temperatures off by | 0.000184639 K | 0.002 | AtMost | ok |
| insulated: warmth gained against heat put in | 0.000217356 1 | 0.001 | AtMost | ok |
| insulated: heat given to the air | 0 J | 0 | AtMost | ok |
| every read returned what was stored | 1 yes | 1 | Within: 0.0 | ok |
| more cooling: die cooler by | 1.23704 K | 1 | AtLeast | ok |
| more cooling: margin after 64 ms higher by | 0.0751373 mV | 0.01 | AtLeast | ok |
| more cooling: a one holds longer by | 0.190692 s | 0.1 | AtLeast | ok |
| cooling set back gives the base run again | 1 yes | 1 | Within: 0.0 | ok |
| with feedback the energy per read changes by | 0.0491579 1 | 0.01 | AtLeast | ok |
| with feedback sensing moves by | 67.1729 ps | 5 | AtLeast | ok |
| without feedback the circuit never changes | 1 yes | 1 | Within: 0.0 | ok |
| without feedback the die ends cooler by | 0.525165 K | 0.02 | AtLeast | ok |
| DQ0 carries the bit that the amplifiers found, and it is received | 1 yes | 1 | Within: 0.0 | ok |
| an amplifier that finds the wrong bit sends the wrong bit | 1 yes | 1 | Within: 0.0 | ok |
| a column read too early sends nothing | 1 yes | 1 | Within: 0.0 | ok |
| amplifiers have decided after | 10659.3 ps | 14000 | AtMost | ok |
| DQ0: the bit is on its way for | 373.093 ps | 373.02 | Within: 3.7302 | ok |
| DQ0: the bit arrives after the read began by | 31873.1 ps | 31873 | Within: 3.7302 | ok |
| DQ0: level in the middle of the bit | 293.41 mV | 293.39 | Within: 2.9339 | ok |
| DQ0: before, on and after the bit off by | 0.0674835 mV | 3 | AtMost | ok |
| runs with another workload are told apart | 1 yes | 1 | Within: 0.0 | ok |

## E05, optics: 77 of 77

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| noise of the reference itself | 0.00485461  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0062722  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00919843  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.9999  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over Mitsuba | 0.999979  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00406925  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00562608  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.00892592  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999898  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over pbrt-v4 | 1.00002  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00264139  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00315938  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00425268  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999997  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00317315  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00357264  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.00452757  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999998  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00469866  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0111252  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0150078  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999898  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00417664  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.0108957  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.0148854  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999898  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00406214  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.0055739  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00662867  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00006  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00394148  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00549173  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.00671467  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00006  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00451841  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00739173  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0109008  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999988  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over Mitsuba | 1.00425  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.0039526  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00697419  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.010688  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999977  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over pbrt-v4 | 1.0054  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00480306  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00801797  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0117637  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999999  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00379355  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00733559  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0131465  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999976  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00404675  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00634148  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0100019  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00001  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00384293  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00686326  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.0119831  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00008  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.0041035  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00691015  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.0120831  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00008  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00138941  | 0.005 | AtMost | ok |
| GPU tracer against Mitsuba, RMS radiance | 0.00872163  | 0.02 | AtMost | ok |
| CPU tracer against Mitsuba, RMS radiance | 0.00969581  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 0.999996  | 1 | Within: 0.002 | ok |
| noise of the reference itself | 0.00390574  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.0068132  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.0104456  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00017  | 1 | Within: 0.002 | ok |
| saturated highlights, GPU over pbrt-v4 | 1  | 1 | Within: 0.02 | ok |
| noise of the reference itself | 0.00289446  | 0.005 | AtMost | ok |
| GPU tracer against pbrt-v4, RMS radiance | 0.00287627  | 0.02 | AtMost | ok |
| CPU tracer against pbrt-v4, RMS radiance | 0.00379396  | 0.02 | AtMost | ok |
| mean radiance, GPU over CPU | 1.00001  | 1 | Within: 0.002 | ok |

## E05, look: 110 of 110

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| volume of the balls | 1.28413 mm3 | 1.28413 | Within: 1e-09 | ok |
| light in a closed hole under a sky of 1, on the graphics card | 2.52984e-06  | 0.0001 | AtMost | ok |
| brightness of a flat face at 0 to 80 degrees, against its formula | 0.000536803  | 0.02 | AtMost | ok |
| glow of an edge, against the sum over a quarter space | 0.00398525  | 0.02 | AtMost | ok |
| shadow beside a wall, against the view factor of a strip | 0.0151796  | 0.02 | AtMost | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00123527 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00994094  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00015  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000845291 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00831845  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.0001  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000151019 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.01112  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00021  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 4.16667e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00147682 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00922154  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00048  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 2.08333e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00170246 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0095951  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00019  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000221213 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00968259  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999372  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00107095 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0105498  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999792  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 0.000368056  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000150914 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0105737  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.998418  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 2.08333e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00119538 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0101807  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00005  | 1 | Within: 0.005 | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000870765 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.011024  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999729  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00123527 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0104818  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00015  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00778804 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0107648  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00011  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 4.16667e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000205024 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00980437  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999769  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 4.86111e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00136435 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0100616  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00033  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 2.08333e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00170246 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00909186  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999808  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000221213 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00955488  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999665  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00235422 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0094252  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999311  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0.000111111  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000134306 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00962973  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00029  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 6.94444e-06  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.00121965 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00964839  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00004  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000593775 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.00952561  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999995  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 45 um from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 1.38889e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.0155894 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0164167  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00129  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 1 nm from its place in the plain solids | 6.94444e-06  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 0.000333333  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000145781 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0105  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 1.00016  | 1 | Within: 0.005 | ok |
| pixels with a part farther than 1 nm from its place in the plain solids | 0  | 0.001 | AtMost | ok |
| pixels where screen and reference name different things | 3.47222e-05  | 0.001 | AtMost | ok |
| largest error in the place of a face | 0.000970971 px | 0.02 | AtMost | ok |
| screen against the double-precision path reference, RMS radiance | 0.0120168  | 0.02 | AtMost | ok |
| mean radiance, screen over reference | 0.999218  | 1 | Within: 0.005 | ok |

## E05, outline: 42 of 42

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0.00109051  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0.00166113  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0.00341131  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0.00518519  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0.00215559  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0.000477099  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |
| share of the line where the part does not end | 0.00239398  | 0.01 | AtMost | ok |
| share of the part's visible end without the line | 0  | 0.01 | AtMost | ok |
| share of the line that is elsewhere when the eye arrives in motion | 0  | 0.01 | AtMost | ok |

## E05, motion: 51 of 51

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| frames without marks of their own | 0  | 0 | AtMost | ok |
| luminance in motion over that at rest | 0.998041  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0055434  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00191  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.30069 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.07503 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00202  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00360383  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.0089  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.4235 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.716907 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00277  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00395771  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00511  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.33071 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.467986 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00147  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0034649  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.999575  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.52057 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.06866 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.99984  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00176524  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.990069  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.14922 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.11076 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.998705  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00145396  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.988482  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.17451 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.916703 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.997028  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0149144  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.995866  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.31142 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.42014 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00015  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00125581  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00174  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.410378 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.524988 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.988075  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00359164  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.994317  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 3.03326 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.294008 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.995304  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00774142  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00804  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.510005 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.84323 L* | 5 | AtMost | ok |

## E05, motion-1440x900: 51 of 51

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| frames without marks of their own | 0  | 0 | AtMost | ok |
| luminance in motion over that at rest | 0.998082  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00551155  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00198  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.30621 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.56594 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.003  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0034203  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.01036  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.44564 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.890061 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00251  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00468177  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00733  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.19004 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.514837 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.01755  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00558519  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.01448  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.34495 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.03454 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 1.00003  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00162786  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.98877  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.16139 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.844541 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.999287  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00148252  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.988935  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.04409 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.713427 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.997527  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.0144352  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.99839  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 1.11698 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.61661 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.999932  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00117723  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00076  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.472165 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.680056 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.987629  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00332683  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 0.993739  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 3.07514 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 0.28904 L* | 5 | AtMost | ok |
| luminance in motion over that at rest | 0.995209  | 1 | Within: 0.02 | ok |
| flicker of blocks while the eye creeps, RMS | 0.00663325  | 0.02 | AtMost | ok |
| luminance while the eye turns over that at rest from the same place | 1.00616  | 1 | Within: 0.02 | ok |
| specks and stripes in even areas while the eye turns, all but 1 in 1000 | 0.371487 L* | 5 | AtMost | ok |
| largest change of a block from frame to frame after the eye stopped | 1.75854 L* | 5 | AtMost | ok |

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
| growth of the process from trip 10 to trip 100 | 52.5625 MB | 64 | AtMost | ok |
| the run on disk is still the same | 1 yes | 1 | Within: 0.0 | ok |
| requests given up when the eye left | 11  | 1 | AtLeast | ok |
| given up bricks that were kept | 0  | 0 | Within: 0.0 | ok |
| the same bricks come when the eye returns | 1 yes | 1 | Within: 0.0 | ok |
| bricks evicted under a budget of 512 KiB | 6873  | 1 | AtLeast | ok |
| most bytes held under that budget | 512 KiB | 528 | AtMost | ok |
| frames without any state to show | 0  | 0 | Within: 0.0 | ok |
| evicted bricks come back the same | 1 yes | 1 | Within: 0.0 | ok |
| values after eviction | 1 yes | 1 | Within: 0.0 | ok |
| a view written down and read again | 1 yes | 1 | Within: 0.0 | ok |
| resize: drift of the focus from the middle | 0 px | 0.5 | AtMost | ok |
| resize: pixels out of square | 2.22045e-16  | 1e-09 | AtMost | ok |
| resize: sizes that lost the picture or the cell | 0  | 0 | Within: 0.0 | ok |
| changes of level that were looked at | 3  | 3 | AtLeast | ok |
| jump of luminance where the level of detail changes | 5.56206e-05  | 0.02 | AtMost | ok |
| the same in the worst of all blocks of 20x20 pixels | 0.000292063  | 0.02 | AtMost | ok |
| control: the worst block when levels do not blend | 0.0547124  | 0.02 | AtLeast | ok |
| the picture says that voltage is painted on | 1 yes | 1 | Within: 0.0 | ok |

## E09, journey: 41 of 41

| Gate | Found | Expected | Rule | |
|---|---|---|---|---|
| turn of the key lamp by its slider | 2.0236 rad | 0.5 | AtLeast | ok |
| share of the picture that the lamp changed | 0.638169  | 0.02 | AtLeast | ok |
| the lamp changed no value of the run | 1 yes | 1 | Within: 0.0 | ok |
| a click on the board picks the supply pad | 1 yes | 1 | Within: 0.0 | ok |
| supply on the card against the record | 1026.3 mV | 1026.3 | Within: 0.05 | ok |
| the wheel takes the eye into the plated hole | 1 yes | 1 | Within: 0.0 | ok |
| the net leads from the pad to the package contact | 1 yes | 1 | Within: 0.0 | ok |
| tilt of the eye after a drag to below | 2.34 rad | 1.75 | AtLeast | ok |
| the return plane is seen from under the board | 1 yes | 1 | Within: 0.0 | ok |
| a click picks the registered cell | 1 yes | 1 | Within: 0.0 | ok |
| play and pause | 1 yes | 1 | Within: 0.0 | ok |
| single steps land on accepted steps of the solver | 1 yes | 1 | Within: 0.0 | ok |
| cell voltage on the card against the record | 620.9 mV | 620.949 | Within: 0.05 | ok |
| bit line voltage on the card against the record | 698.5 mV | 698.466 | Within: 0.05 | ok |
| a click on the waveform moves the playhead | 1 yes | 1 | Within: 0.0 | ok |
| slow motion against what the time bar says | 1.15463e-13  | 1e-06 | AtMost | ok |
| seeking back shows the recorded state again | 1 yes | 1 | Within: 0.0 | ok |
| a part of the read repeats | 1 yes | 1 | Within: 0.0 | ok |
| the quarter of an hour plays to its end | 1 yes | 1 | Within: 0.0 | ok |
| die at the end against the record | 311.068 K | 311.068 | Within: 1e-09 | ok |
| the picture says that temperature is painted on | 1 yes | 1 | Within: 0.0 | ok |
| a branch is solved beside the interface | 1 yes | 1 | Within: 0.0 | ok |
| only the cooling differs | 1 yes | 1 | Within: 0.0 | ok |
| both runs repeat the same reads | 1 yes | 1 | Within: 0.0 | ok |
| cooling of the branch | 25 W/m2K | 25 | Within: 0.0 | ok |
| both are seen from the same place at the same instant | 1 yes | 1 | Within: 0.0 | ok |
| the table and the two places give the same numbers | 1 yes | 1 | Within: 0.0 | ok |
| die cooler in the branch | 1.23704 K | 1 | AtLeast | ok |
| margin after 64 ms, larger in the branch | 0.0751372 mV | 0.01 | AtLeast | ok |
| the export says what its picture shows | 1 yes | 1 | Within: 0.0 | ok |
| the exported picture is whole | 1 yes | 1 | Within: 0.0 | ok |
| a section opens, moves and closes | 1 yes | 1 | Within: 0.0 | ok |
| every panel fits the window and leaves the header free, at three sizes | 1 yes | 1 | Within: 0.0 | ok |
| a click on the board picks the trace of the bit | 1 yes | 1 | Within: 0.0 | ok |
| the net leads from there to the connector | 1 yes | 1 | Within: 0.0 | ok |
| the bit on the card is the one in the cell at the last stop | 1 yes | 1 | Within: 0.0 | ok |
| arrival of the bit on the card against the record | 31.87 ns | 31.8731 | Within: 0.005 | ok |
| level of the bit on the card against the record | 293.4 mV | 293.41 | Within: 0.05 | ok |
| voltage at the finger on the card against its curve | 293.4 mV | 293.41 | Within: 0.05 | ok |
| voltage at the finger in the middle of the bit | 293.41 mV | 293.41 | Within: 0.05 | ok |
| the bit's card shows its values and button above the scale bar | 1 yes | 1 | Within: 0.0 | ok |

Worked out again from value and rule by this script: 622 of 622 gates hold.
