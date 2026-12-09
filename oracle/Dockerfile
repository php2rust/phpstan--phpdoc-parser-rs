# The PHP oracle: the PHP version recorded vectors and parity manifests come
# from. Recording and comparison only; never deployed. phpdoc-parser needs
# no extension beyond those of the official image.
FROM php:8.4.27-cli-bookworm

# /work is this repository (read-only); recorders load the package from
# /work/upstream/<package> (scripts/fetch-upstream.sh).
WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
