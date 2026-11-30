18:11  up 23:06, 1 user, load averages: 6.72 6.89 5.43
| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| qwen35 4B Q4_K - Medium        |   2.54 GiB |     4.21 B | BLAS,MTL   |       4 |           pp512 |        233.17 ± 7.97 |
| qwen35 4B Q4_K - Medium        |   2.54 GiB |     4.21 B | BLAS,MTL   |       4 |          pp2048 |       206.93 ± 27.29 |
| qwen35 4B Q4_K - Medium        |   2.54 GiB |     4.21 B | BLAS,MTL   |       4 |           tg128 |         18.97 ± 2.13 |
| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| gemma4 E4B Q4_K - Medium       |   4.62 GiB |     7.52 B | BLAS,MTL   |       4 |           pp512 |        180.95 ± 7.25 |
| gemma4 E4B Q4_K - Medium       |   4.62 GiB |     7.52 B | BLAS,MTL   |       4 |          pp2048 |        196.77 ± 9.55 |
| gemma4 E4B Q4_K - Medium       |   4.62 GiB |     7.52 B | BLAS,MTL   |       4 |           tg128 |         19.03 ± 0.26 |
| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| qwen35 9B Q4_K - Medium        |   5.28 GiB |     8.95 B | BLAS,MTL   |       4 |           pp512 |        114.23 ± 5.07 |
| qwen35 9B Q4_K - Medium        |   5.28 GiB |     8.95 B | BLAS,MTL   |       4 |          pp2048 |        110.46 ± 5.04 |
| qwen35 9B Q4_K - Medium        |   5.28 GiB |     8.95 B | BLAS,MTL   |       4 |           tg128 |         10.32 ± 0.34 |
18:18  up 23:14, 1 user, load averages: 13.25 12.61 8.84
