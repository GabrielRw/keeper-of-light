| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| qwen35 9B Q4_K - Medium        |   5.28 GiB |     8.95 B | BLAS,MTL   |       4 |           pp512 |         91.81 ± 4.52 |
| qwen35 9B Q4_K - Medium        |   5.28 GiB |     8.95 B | BLAS,MTL   |       4 |           tg128 |         13.00 ± 0.21 |

build: 8642541b2 (11960)
