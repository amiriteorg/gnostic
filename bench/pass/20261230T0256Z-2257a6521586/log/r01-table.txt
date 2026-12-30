| Drive | Feedback | Arm | Window ms | 1 s | 5 s | 20 s | Largest error K | Supply work J | Wall time | Rejected |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 A | active | gnostic monolithic | 1 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 1 ms | 0 |
| 1 A | active | gnostic partitioned | 100 | 304.466661 | 314.855722 | 321.520612 | 2.9e-07 | 213.648589 | 3 ms | 0 |
| 1 A | active | gnostic partitioned | 50 | 304.466661 | 314.855722 | 321.520612 | 3.8e-07 | 213.648589 | 5 ms | 0 |
| 1 A | active | gnostic partitioned | 25 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 10 ms | 0 |
| 1 A | active | gnostic partitioned, one window rejected at 1 s | 50 | 304.466661 | 314.855722 | 321.520612 | 3.8e-07 | 213.648589 | 5 ms | 1 |
| 1 A | active | preCICE | 100 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 400 ms | - |
| 1 A | active | preCICE | 50 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 440 ms | - |
| 1 A | active | preCICE | 25 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 850 ms | - |
| 1 A | active | preCICE, at least 6 iterations | 50 | 304.466661 | 314.855722 | 321.520612 | 4.0e-07 | 213.648589 | 570 ms | - |
| 1 A | frozen | gnostic partitioned | 50 | 304.423984 | 314.269904 | 319.865241 | 1.9e-11 | 200.000000 | 3 ms | 0 |
| 1 A | frozen | preCICE | 50 | 304.423984 | 314.269904 | 319.865241 | 1.8e-11 | 200.000000 | 220 ms | - |
| 10 V | active | gnostic monolithic | 1 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 1 ms | 0 |
| 10 V | active | gnostic partitioned | 100 | 304.382365 | 313.740433 | 318.525781 | 4.3e-07 | 188.623544 | 2 ms | 0 |
| 10 V | active | gnostic partitioned | 50 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 4 ms | 0 |
| 10 V | active | gnostic partitioned | 25 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 8 ms | 0 |
| 10 V | active | gnostic partitioned, one window rejected at 1 s | 50 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 4 ms | 1 |
| 10 V | active | preCICE | 100 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 410 ms | - |
| 10 V | active | preCICE | 50 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 470 ms | - |
| 10 V | active | preCICE | 25 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 690 ms | - |
| 10 V | active | preCICE, at least 6 iterations | 50 | 304.382365 | 313.740433 | 318.525781 | 3.9e-07 | 188.623544 | 600 ms | - |
| 10 V | frozen | gnostic partitioned | 50 | 304.423984 | 314.269904 | 319.865241 | 1.9e-11 | 200.000000 | 3 ms | 0 |
| 10 V | frozen | preCICE | 50 | 304.423984 | 314.269904 | 319.865241 | 1.8e-11 | 200.000000 | 230 ms | - |
