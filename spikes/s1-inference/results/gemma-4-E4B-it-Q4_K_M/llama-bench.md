| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| gemma4 E4B Q4_K - Medium       |   4.62 GiB |     7.52 B | BLAS,MTL   |       4 |           pp512 |       179.62 ± 14.72 |
| gemma4 E4B Q4_K - Medium       |   4.62 GiB |     7.52 B | BLAS,MTL   |       4 |           tg128 |         20.26 ± 2.38 |

build: 8642541b2 (11960)
