| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| qwen35 4B Q4_K - Medium        |   2.54 GiB |     4.21 B | BLAS,MTL   |       4 |           pp512 |       265.35 ± 10.66 |
| qwen35 4B Q4_K - Medium        |   2.54 GiB |     4.21 B | BLAS,MTL   |       4 |           tg128 |         19.52 ± 1.01 |

build: 8642541b2 (11960)
