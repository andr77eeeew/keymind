import re


def slugify(title: str, limit: int = 60) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", title.lower())
    return slug.strip("-")[:limit].rstrip("-")


assert slugify("  Hello, World! (2nd)") == "hello-world-2nd"
