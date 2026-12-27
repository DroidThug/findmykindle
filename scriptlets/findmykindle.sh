#!/bin/sh
# Name: findmykindle
# Icon: data:image/jpeg;base64,/9j/4AAQSkZJRgABAQAASABIAAD/4QBMRXhpZgAATU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAA6ABAAMAAAABAAEAAKACAAQAAAABAAABLKADAAQAAAABAAABwgAAAAD/wAARCAHCASwDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9sAQwACAgICAgIDAgIDBQMDAwUGBQUFBQYIBgYGBgYICggICAgICAoKCgoKCgoKDAwMDAwMDg4ODg4PDw8PDw8PDw8P/9sAQwECAgIEBAQHBAQHEAsJCxAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ/90ABAAT/9oADAMBAAIRAxEAPwD8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//0Pxjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//R/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9L8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//0/xjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//U/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9X8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//1vxjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//X/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9D8Y6KKK/WD4sKKKKACiiigAooooAKo3WpWVm4juZQjMMgYJ4/AVerivFMJMsc+5cABdufmOcnOPQY615+Z4qVGk6kFqdOEoqpPlkb39u6T/wA/A/Jv8KX+3dJ/5+B+Tf4V5qKU4NfM/wCstb+Vfj/mev8A2TT7s9I/t3Sf+fgfk3+FL/bmlf8APwPyb/CuE+yizaNr5W+bY/lg4Zo3BIO7kDjHUZ5qCUmeV5tipuJO1BhVz2A7D0qnxFXW8V+P+Yv7Kp92et6fFcaurNpdvLdhU8w+VGz4TcVzgDPUEVFOwtkDXIaIsdoV0ZXJ9ApGc+2K5fw54w1XwtDcx6Hci1M0iPuKBpGVT9wuOQuOWAxnFe4eCvi9oqy3GreNwbnUw8nkTIhIjiABCRxniPdzyOTj5jyK+gy7NaNZRhUnyS6tr3fzv/W55GNwtaleUIc0elnr+VjntO8HeKNVhFxZ6ZP5bdGkXys/TzNpNY+v6bf+F2jGv272YlyEZhlWI64K5BxXZeOPE3izU4E8a6PbT6Tot7GbRJfPG64j3thvL6q3BwQDgd/Xz/4meMtQ8XtbSXNqbO0GHtVb5zJHypcNjAORhwCMkDgFa6MxzKhSpzVO7krWutJJ9e6Xz9LnPgcPXqTi52UXe9nqmunr/Whlf25pX/Pcfk3+FH9uaV/z8D/vlv8ACuc0/wAQPp+nalYS2sV21/AkKSzLveDYwIMZbO35cjjnp6VH4cm8PQ3u7xFbyXVuw27I38rDEj5mfaxCgZPyjJx6V87HP6jcUnHXe6en4ntPLYpN2enpqem+HtK1DxWZh4fga8+z48wrhQu7pktjk4rCn1G1tZvs1yWilwDsZGDYYZHBHccimaZpEMu/WfAOtvp97CT/AKJdTC3n2g8eXMCscvHVTtPsa5nXfEXiLUNcg1XXXJ1G18tTIFCOfKOVJwMEj1x6V2Vs7lClFuPvd94teWuj8n+Bz0sApVGk9O2zT8+68/zOuuLuC0iSa4bYsmduQTnaATgD6/5wcV4tVsJ5Vgt5DLI3RUVmJ4zwADmvoq58G6HZ+F3vvBenPq012qtaoZuIWniKO4ckEDaxJGfvcjFfJd5omsaFeSNOGgMM0tq0qEqvmIMSKGGD0bn1Bruzipi8HyuSTT7J2+/b+lc5MtnQxPMotprva/3bnSf27pXX7QP++W/wpTrmlKcG4H4An+ldPe/A3xENQgh06ZJ7WWOFmuCAqh5DhgACSVUfNnuCO9eM6nbxWeo3VpA3mRwSuisf4ghxn8a8/H47H4bWvSUb7b6+mp2YWlha/wDCnf8Ar0PS4b6xnga4S5jCqGOGcKx29cK2CfwHPaqjazpsZAkm2kjIyrDj8q6OTTvD3/CptIuNTuY7efzLmVB1nkbcyhEA7Fgu5iMAA968UmnnupWnuZGllf7zMck9uTRmGbVqCh8L5kn96v30HhMJTquW+ja+527HrSOsiLIhyrAEH2NOqtZf8ecH/XNf5VZr6GnK8UzzZKzaCiiirJCiiigAooooAKKKKAP/0fxjooor9YPiwooooAKKKKACiiigArkfEdm9xdWwtyZp5FZRCisz4XnPA5ByenPBrrqiudYntUtbOOB47eK5S4nuYSUcnBSKMuBlRndyOeSQDjFeZm9OMqDUnbY6sFOUaicUea6fZvdSM6oHjt1MsmchdidQSOm44UH1IFdBeJo+pv8AZ/D+m3EUoi8wKW34VPMkmLd2CrgKw2/KpJGa3NVTUNYna6aSKCfW9RZLiFoVgNu6HCDzG2gIwY5+78yncMjNej22t+ANEnh8TXthcSy2lolpYWsj+WJBHkM8pQbgTGyg5G1yzYyBx81hsvi24uSS6trp+PTpvd2PTxGLkkpKLb7Lv+HXr21PKdN8Ma2+ijX5tIE+lW8gmkuWfYJEyV8rduAwSjDgbskeq19CwWXwqPhm+8SXmnx29hb2y2v2e2u0la4DsskG7DBhcrg5JGODyQMVg6S3i6HwpN4Q1bw1ajwuLhZgZnZJwt8T5UsTs+0+VuBJI+UD5+jEQeFfhtD4ibUfAuoeIoprnRInks7KJ1MUt/PFul2yrncIygVgM9zwAc+/l+GdJxjSp8zkvtJL3tdrrbe3e1up4uNxCqJyqz5VF/Zb+HTs9/yvfoeQ6hpdt4t8Tzx+CLSUxSRGcQOqRtGIk3SAfMQVUDg5y3pk11Hw58HafqF3a6z4tHk+HPMeOW481ERZIlD7ZA3O1h8uV5yeDmu28H/BTUPHHifU4r+NdFs9KmSGdLfc6LIAvmQo7k/Oqk5b5hu9iK+o/h98FdA8I2T2+rW1prNwk7PBdSW48xYyBhSGLAEHPIrXJOF6+IqqtOFo3e+zs9rb23/4Bjm/EdGjTdKM9bLbfVd9r7f8E+TfE+jyW8Nw3wvg1DU/DQSSSUXVqZLWEkcvbvJ82QP4gA3HU149c3Vnd6alttuDNAVEAaUPEiHJlG3aCCzncMHjoc9a++Pj1B4k0zwxPqVj4g/svTVVIktYYG82eXOcecpyi4HYAAdc5r5L+HfgrUfiDr1rYmCSS0t2jW5mhYI0NufkUqCNvyt8zcZOefWss/yuUMWsNSu2+llbXsrtpddfU1yTMozwrxFR6LrfXTu7JN+h5pptrorXbjV5Z47QRvh4og7+bt+TK7gNu/rznHvVPTbS1ummhmmWCULujZztj+XJYE4PJAwvTmvpv4/aLq+j6/Yalbab5UMFqlkLtxE63kiRnfJ5PO08nkjqAeDivDvCHhR/F/iG38N3F0tlNdbo0klO3EuPlU5HOTxjr6c8HwcblkqWI+rJXadtrXv/AFp+bPYwmYxq4f6w3ZNX72t/X/AIPEOnwx6PpWq2dnNZ/wBp+c7RsP3GImCq8JLM+08g7u4OOK9D1fT4/G3wzTXrSxePUfDaxW085Mf7+HA2namCuwEYyOVPU1Y0LWL/AOHuqXvwp+KEDS6FdZhkBO42u/7s8D/3D14+uM5B+2E8K6IujPplrBGLW5tUttygEvCE2Jlh97Cng19bw/w6sWqqUraWlFqzUun4q99OqPnM6z14Z02431vGSejj/wAM7W9GfK37OR0aSy1KKMNFq0GBKu87ZYWOVfYeNytlSR2x61pftCWNnb+EbW5VFjla/DDAA3M8bbyfU4AyfpXgcd54i+FHj2S8EeLiwlaOWNshZojwQf8AZcYIP0NdZ8afiPo3j2y0FtDd0SITPPBIMPHK20AE9DwDgj9OlRSzyismq4KqrVI6W2vrv6rr6XNKmU1XmlPFU3eEtb9tNvR9D2/w7r72HwftfE2qN89tYtgnqzITHEPqSFFfCzksSzHLMck+5r0vxB8Rp9Y8BaH4JgiaBNOB+0Nn5ZSpPlYA7AHJz1P0rzNEeR1jQFmcgADqSegr5/ibOli1Qpwd1CKV+7aV/wDI9nIsreH9rOas5Sb+V3Yt2NuL25hgnnW2hZlRppNxSME9TtBOOvQVCyqsjKh3qpIDDoR6/jX1VrXwR1hvD2i+G9BPlyeXLcahLI4WJ7jaNilQNxOSVU9FGT1Jz5xqt/4K03xbqEOqaf5q6fZxWUUVn8okvI1VXl3HgbSCAcHPBwTms8bw1Ww6X1j3dtXezurtfL89DTC53SrN+x97fRW72X3/AJGfZ/8AHnB/1zX+VWakluxfyvfCMQi5YyeWv3U3ndtHsM4qOvrqaSikjyZPXUKKKKskKKKKACiiigAooooA/9L8Y6KKK/WD4sKKKKACiiigAooooAK+j/g3pdhqfhy+ivreOdDddHUN0RcdfTtXzhX1N8CU3eHL89f9LP8A6LWvf4apqWKSkrqzPB4km44VuLs7o8o1TwJqOpfETQHvLKeHSL2a5hgRA0f2ZIpJCjmQhsyO2Zvm65A6V6P4t+ANlrYNxY3DRx2NowgRRuuricElFklfjy1Xai4GepPPX6Rhh4+taUNsTjAr3IcGYRRqRqLm5nf00X4X1tt02PmqnFmJbhKD5eVW9df8tPxPlzWvgn4mSx1bUtP125nuYLORbWAKj+cZosXEWCBtMkgyGHZumck9r8H/AIQ33hFjrXiF1OsPJJIxgdjHKsyD5ZI2AUPE+7ay+p5wcV9BRQVq29ruPStKPC+EpVlXinded1fv6/ojlr8S4qpRdGTVn5W07GfYaTbwb/s8KRec7SPsUDc7/eY46k9zUev3beH7W3vTD5sTy+W4zhsFScr78dO9dbPJaaPpt1q98dltZRPNIfREGT/KvmfxD4+8Ra3pZ1V7yzhtp3DR6X5Ydwg5Vnk+9vHcgjHavm+PeKYZfhXTpz5ask+WyTs11aelunX0Z9V4e+HmPz+tKWHiuSFuZybS16Kybv17Lq0eveI/Cml/EXwxHp1zPLHpt1JFM4iO1pEjbPlknOASOcenFWdI8H6H4be8fQrNLMXzpJKqZClkQICB2+UDp169a5r4W+P9I1PyNCvmexuHzHbwsA0RJJbG/wC9vbtnjGAOeT7XdWRXtXocJ5rQzDDQxnuupZKTXRparulq7eTPE4syDMMnxDwOMjKC3SezTe/Z7fej5A+M3wWvvGmp2uu6PcTNf3EtvaEFgIbW1UOZJNo5bLbSRn8DXpehfDDwpoN9cazHZJNqd5I0s00oEn7xyHbZuHADglT94ZxmvYHg9qga3HXFe5RyTDRryxHLeUtfn/TPEqZ1XlRjQcvdWh8xfHr4Wp418OtrGnQ79Y0tGZAB800PVo/cj7y++R3r5++A3xdvNN1K18B+K7gHS5cx2VxKcNA/8MTMeNhPAz9047dP0Ue3r4X+OvwC1dr+58S+CrD7XaXRMs9tF/rIZOrMi/xK3XjJByMYr5niXLK+HrxzPAr3l8SXVf1v8n0PpuHMyo16Msuxjsn8LfR/1t80eqfF/wCF9v450OS5s4V/tmzQtAwGDKo5MTeoP8PofYmvzRvLV7WVomBXBIweo9jXuHgL4yePPhkfs7P/AGtppPzWlyzEx44zG3LJ7jlfUV5b4m1mDxHqt/rNtbfY1u55ZhCG3bBI5bbnAzjPXA71+dcV5phMdyYmlFxqbSX5O/X8/I++4cy7FYTmw9V80N4v81Y5XGa7f4b2Can498P2Mg3JJew5HqFYNj9K4kmprW6urG4S7spngniOUkjYqyn1BHIr5PC1VTqwnJXSadvRn0eIpudOUYuzaZ94fFr4q6X4OsbjSdIuFuNemBRVQ7hbZ6u56Bh/CvXPJ46+FfCWxjnsNSlHhjUNe1PUVeGOeMLHDDG6lWInkyA7EnLYyAPc1F8H/g1d/EGU6/rjPb6JDJgsP9ZcuD8yoT0H95vwHOcffVpZ29jbwWNnEsFvbqqRxoMKqqMAAe1ftGV4DGZxWWYYn3Ka+BWT33eunza9Efl+PxuGyyk8HQ9+b+J3tt00/JP1Z+ed3atY3U1i8P2Zrd2jMW/zPLKHG3f/ABYxjPfrVet3xR/yMurf9fc//oxqwq8qpBRk4roe/TnzRUn1CiiioLCiiigAooooAKKKKAP/0/xjooor9YPiwooooAKKKKACiiigAr62/Z9i3+GdQPpeH/0WlfJNfZH7OMXmeFNSP/T6f/RSV9Fwt/va9GfO8Uu2Dfqj3mC3rVhgwRip4batSC2Oelfo80flzqEMNtnqK2La25FTwW4wK1YbfOK5pozVQ4j4p6dd3fww8Rw2ClphaM+0ckqhDMP++Qa+D/CMjX90kUfz7sAelfqJagAbT365715xqXwP8AahfpqenWz6LcBizmzIRJCeeY2DKPqoFfjPiVwLis0lCvhZLmirWenW+n3n9GeBnjBguHo1MLmEHySlzc0dbOyVmvl0v6HF+HvhXCo0m6fal48iT7R1WONgxc+g7D1Ne7XsALE4q/pmkWOkWwtrBGzgBpHO53x03N/Tp7VLLayyZO016HhtwXUyXCShXqc1Sbu+y7Jf5nzfjX4pR4ozGFbD03GlTTjG+7u7tu17dLK728zjXtuSSKia1rrm06Y/wGq8mnyL1Q1+nRqx7n4vquhyD2nNV3tsdq6qS1I6iqj2w9K3TuCqHx/8Y/2d7TxpLJ4i8KiOz1lstLEw2xXJ9cj7kh9ejd8da/NnUNLm0u8ltZUKMhdGVuCHQnK/piv3aktq/KD9o/QU0T4sayiLtiuGjvEA4AM4Uv8AmzGvyTxDyCjTjHGUlZt2fz6/gfrPAGfVaspYSq7pK6+XT8T5mA9antoftN1DbLx5rqn/AH0cUs8QTDL0IX88c/rWr4ViSbxRo8MvCSXlup+hkUGvyilC81Hufp9SXLFs/WrStBsfD+k2miaZEIrWxiWKNR2CjqfUk8k9yas+T8wrpbi3/eMMdzVIW+GH1r+vqdJRioxVkj+YZVnJuUnqz81/FQx4o1gel5cf+jGrBrofFox4r1of9Ptz/wCjGrnq/GsR/El6s/Z8P/Dj6IKKKKxNgooooAKKKKACiiigD//U/GOiiiv1g+LCiiigAooooAKKKKACvtj9mWLf4R1M/wDT8f8A0UlfE9fdP7LMW/wbqp9NQP8A6KSvouFv97Xoz5ni5/7FL1X5n0hDb9K2ILcAU63hwa2oIMiv0aoz8mbIYLXPTpWrFb4wMVYhh44FdJp2lyXJGF4HJrhr1VFXb0LpwlOShFXbMi1sXkIVR1rcWzt7fi5bL9lUZJroPs8Fom3O337mqwn28W6hffv+dfKYvFYzEPlwiUY/zSV/ujp97a9Gfd5dgMpwK9pmknUn/wA+4NL/AMCnZ29IpvzRTSO4f/VWixKP4pTz+Vb1jNYW+DexpOfQcCsdllc5YkmlW0lc5Ck15NXhCNb/AHvE1Jek3BfdDlPVreJnIvZ5fgKNKP8Ag55fOVTmf3WPRLXxV4Qt1CXPh6GcepfB/lWi+s/CzUl23Giy2bH+KGXdj8CR/KvLH0+cjiM/lVNrOVOqla8ufhnl7fNRrVoS7xrVfyc2vwPFqce42T/fU6cl2dOC/KKPQr7wV4P1UF9B1QK56R3C7T9M8fyrzPWfB1/pjEOmV7MvzA/jU2+eI/KTWvba7cxp5Mzbk6YPNd+HyrOsBrhsT7eC+zUSUvlOKX/k0X6njYrMMJiNXS5Jf3b2+53/AAZ5dPZPGSGGDX5g/tfRxx/FGKMDmbTbcn8Hk5/QV+xF1Z2t+pdQAfavyM/bGt3g+Lc7lTstNOt0zjrlWY/+hVx8UcR0sZgHSacKikrxlut/vXZq6Pc4AhbMd9OV/ofDs0UkUSxuuNqhz7b+lV7e5ktbmG6hOJIXV1PupyK09VLmZwn3SsfT/ZXpWJX5FLR6H7tuj9wtPuItW0uz1WL7l7BFOp9pUDD+dOMGHFUvh7aND8PfC8bcldLs8/8Afla6b7Odw471/XmDqOdKEnu0j+WMSlGpKK2TZ+VPjEY8Xa4P+n65/wDRrVzldN40GPGOuj/p/uv/AEa1czX49iP4kvVn7dh/4cfRBRRRWJsFFFFABRRRQAUUUUAf/9X8Y6KKK/WD4sKKKKACiiigAooooAK+9f2UV3eC9W4/5iJ/9Ex18FV9Vfs//Ej/AIQvRr2wubL7VaT3XmMyNtkU7FXjPBGB04+te5w7XjTxSlPazPnuKMPOrg5Rgtbo+/4Ic1swRYFebaD8TfBGsRhk1KO0k7x3P7ph+LfKfwJr0PRdb8P6tMItO1O1umBGRHMjH8ga/RJV4S1Uj8knh6kPji18jtdE0aW/mWNRx1J9B6mutvJbfT0+yWmDt6n1NZ3iDxXofgLTBp1y5OoToHdUXcwB6DPAH515zpPxC8O6pLsuJWs5CeBMMKf+BDI/PFeRVanL3tjXCurGLnTT9TvtrzNuY1eisvl3ykRoOpPFWbKO1+z/AG3zFkhAyCrAg/iKsxyaVqO2Yzx3LD7sUbhlH1ANedmGLqRXJh43k++y9T2slyuhN/WMfNxpLtrKXkl+r0XnsUYpZGbZpdi1zj/lq/yR/wD163LJbm3cSX8kTf7EY4/M02S4mkAQHaBwAOAPwqrIBGnmTMEQd2OB+Zr5mpwxUxHvY3EzflFuC/8AJbP72z7Gp4hYXDx9jlOApwX8017Wb8253iv+3YxPQrLxN4cgUJdaRFOO5LYP8qsXVz4A1ZMLaS2Eh6FW3r+Rz/KvNlg81PMiw6nuOR+dRGF1PHFec/DfBKXPh69WnLuqtR/hKUov5o+fr8b4urdYinTkv+vcF+MUmvkzR1jw5aR5ksp1lj7HofyrhrmykhOHFdQk8sZ2v8y980yaMFcp88R6r3X6V6uGxOYZbZYyXtqX86VpR/xJaNecUvTqfLYurSqS5qceXy3Xy6nIxPJC25Tx6V+dX7VvxJ8AeJp9Z8KXGltH4j0G6SGO9Qrskg2BnSQdSQ5IUYOPUcg/pLNbbZvLUZycV+B3xovk1b4m+K9YhkJhm1a4/FVkfH6YrzvEnDUqlGjUt7ylo+trar07o+y8PMvjWxcpyv7quvW//DnkV3Iix7R1DSLj0xgD9KyDzWzqkAjRSeuf5lj/AIVi1+Sz3P3ZH7m/Dm5t9V+HPhfUbY7optMtCMeoiVSPwIIrpLgwW4EtxIkKA/edgo/M18GfBn4367pvwp0/wvplvF52lvND9oky7BWcyKAnAGA+Oc9OlR6rrer67dfa9Zu5LuQnrI2QPoOg/AV/SOX8S03haUoq7cV+Wp/P+L4VqrE1FOVo3dur30PD/GrI/jLXnjIZWv7ogg5BBlbBBrmau6n/AMhG6/66v/6EapV8NVleTZ+k0o2ikFFFFQaBRRRQAUUUUAFFFFAH/9b8Y6KKK/WD4sKKKKACiiigAooooAK9l+G9t52k3Lek5H/jq141X0Z8HLL7ToF6+M4uiP8Axxa7su/inn5m7UWdCtlgYxXY+Ctbl8H+ILLX7e3juJbGVZVSUEoxXoCAQf1qz/Zn+zT10sdhXv8AK73Pl5zUk4vY6bWfiXruv6xcatqoW4+0uXZR8u3PQKfQDgA54rpfDGqwa/qltpljZzSXFw6oi/KMsx+vSvOl0weldBoV9qPhm/i1fSpTb3NuSUcAHbkYPXI6GtFUl1ZzSow5bRR9Q+LfFGleGYP+EC0qdBPEB9pcceZIRkqD3x6fh615IY5mm81CQ/UEcH868g1LVLe7upLm+ufOlkYsxGXJYnJJPqTXoHwwW68QeI7bR7B3RHJZzIRsWNBlmwc9BWcq6uJYaXLue0eGE8cXD77LUp441GGaRy6Af8DyM/Sumn1PRLJx/wAJRefbGXqZpdqn6An+VeQ/Ef4k3Ucz+H/Bcn2bTYCU8xPvykdWz2GemK+e5tOudTma5vJWmlfJJclmPryea+WzOlUxEnGdSSh2i7X9Xv8AdY+7ybGYXAUr0cPCdV7ymua3+GPw/OV/RH6CaV8ePgx4WXy7iwgk97ed2k/8cBH5mr5+Nnw78cRvaeE7oaBqT8Rf2lHvhY9huRxjPuR9DX5uvY2kCP57hWDFQO54BGPwOfpXManrSaMR9lOX3lcg5GMdc/56EGvjquR0MNJ1sNialOX/AF8lJfOM3JfgPGTqY66rUoyv/cjH7uVI+tfHPxQ+NngDVnTV0spoOWQC3/dSoO6OpDfrkdxXJ3n7XGunSmks9CtYblFJaVpZHRdv3j5eAeOuC3514rf/ALQGpt4Lu/B+p2q38cgQ20suTJaMPveWe4PAwegJ+lfKl1r2sXEzw28RKFdrbM4wCdpJPGQCBz2FerguMa8IctaV5LS62fn5eh5GF4NjUu61JKz6dT6b8W/GPxxrcFzqWqeILgBFZhFBIYIwQDgKke0Y+ua+FdTmkvLoWrkku43k8kk4JJ/AVs61f3NgAb2537vuQg5C9f5ZPt+lcvY3bSzS6hMvyRLjA7s3T9K8TOM5li3FS6H2uU5RDCxfIt/kZt6TI0+4/wCrb/0Inj8KyqtXcgedyp+VsE46ZxzTJlG2OQAAOvQeo4P+NfOS1PbR6T8M/Ftt4evZ7HUWK2t6BhuuyRehI9COD+FfQthrFhevujkBUnaoHPI4Yn8cj8M9xXxVW3p3iDVNMGy3mOwYO084wc8envX0WVcRVMPBUpK8UeNj8mhWk5rRs9X1MqdSuypyDNJgjv8AMao1FDK08Mc7/ekUMfqRk1LX2cZcy5u54rjbQKKKKYBRRRQAUUUUAFFFFAH/1/xjooor9YPiwooooAKKKKACiiigArqfDXivxD4ZlaTRboxI5y8bAPGx91PGfcc1y1a+nwebGzdcGoqSkleLsyZxi1aSuj2K1+NviRCDc6daTAdcB0J/8eP8q1ovjpfCVfP0WExdwkrBvwJBH6V4s0AQHuQCcfSmt9nRA5YFSN2e23ufoKX9pVo7zOL+zqMvsH0Wnxp0S5+RreWxJ7sgkx+IP9KsDxj4b1Mbn1ZHIGdshKH8mAFfL8moacoQ+aMu23HXHfPFczdeJ44BJKqAkBSozkH2JHrWVXiTlXvtMqnw8pfAmj7WttU0F7d7xLyJ4YvvlWBKfUda6HTtXtrGZLcziO7aETbA2G8tkLEj1AGRxX5+aP4oWWe2huOJFO0OOMjgqD9D/Ie9e9aBpl5qLRF2LlcYOc4HtXi1uLG37qPSp8MpfFI+gLbxno9ydxYhmBwpGOcDH9f0rNa+1O/uJHsAVikII4wQQ3DDrzjjnmu4+HvwW1/xPcW9vaWju05AQbCzsT/cQZY/y96/TX4RfsVw6SIdS8bsLMcMIF2yXJ+vVI//AB5vpXh4vPK0170rHp4fKaUH7qufm/4b+CXjf4jXsI06zk82YKAFQszEDaWVByc85PA9TXQ+L/2UPiD4YUnV9MuIQoxvlt3VD/wNdyn/AL6r98fDfhfw74SsfsHhrT47CIj52UZlk93kPzN+J/Ctl1dAQrFQeo7H8K8SeNbd2j1YYWytc/lp8Q/CzV7Hcz2jSKv/ADzw38sn9K8Z1vSLyMG2KGFF/gA2/n3r+q3xR8Mvh14wDJ4j8NWN7I/BkEQim/7+RbWz+Nfnt+1R8D/2Zvhf4YuNS1PXb3RNXuY2NppURj1GaZiPlxFJtZEz1dpAPQk8UoYiMnZXua+za1Z/OZrTefq8sKt8qNsBPQY6mq95fxtAtjaLthTuerH1/GvR/GumeE7GGeTAh1GTmOKInOSerjkAe3WvIq6JJx0GncWnbyU8vtnI9qZRWQxaUd6bSjuKAPWrL/jzg/65r/KrNVrL/jzg/wCua/yFWa/VKPwR9D46fxMKKKK0ICiiigAooooAKKKKAP/Q/GOiiiv1g+LCiiigAooooAKKKKACq03iJdGkSJ1yCwYkdSpyCPwIBFWa4TxUT9shH/TP+pryc6rSp0HKO+h2YGlGdTlkX9S8VSXQLITG25CAvbA+bn0PP41hvrl60flGU4UELjsCckfj/QVh0tfCTxM5O7Z9HChCKskW/ts68KxHGOvaqzMzcEk/jTKKxbZqdRoXhfVNYKTxAQW2f9c/Tj+6By34ce9fqz+xt4N+FvirUl0z4g+MLTw7JZsiobsETXef+eTOPIj9Muxb0B61+WWg+N9U0W3SwKJdWiE4jkH3cnJ2nqOea9X0L4g6JLKr73sJR2b5kPsCOf51vGMXGyepnK/U/rs8E+BfCXgnTUHgmwiSCZRm8RhPLOPUzckg+gwvpXZqRnLde/8A9ev5n/hZ+0f8R/h9suvB3iG4toeCUhlLwN/vRNlT+K1+hPw8/wCCkk5WK1+JWhw6gvAa6sj5Ew9yhyjH6Fa4amDqLXc0jUWx+sccwjB2nH+e9VNS1iy06wn1XW54LWwtVLzXFwwjREHUljgCvivX/wBvj9n/AEvww2uaJc3Wq6m3EWmGFopA+P8Alo5BQL7qWPoK/Ib9or9tLxn8S7yRPEN7ss42Jt9KtWK28XoX5yzf7TEn6dKzp4aUt9EU5peZ+h/7Q37f+keH7W80L4OFEZAySa1cr8q+v2aN+SfRnH0XvX4R/Ez40694q1W8vzfT3l5eMWmvbhzJPIT1OWJIrzbxT4z1TxDcNLey5XPyxjhV+grgJpi5yTXZFRgrQ+8izerGzyvLI0kjF3Y5JJySfeoKOvNFSMWkoooAKXvSUooA9asv+POD/rmv8qs1Wsv+POD/AK5r/KrNfqlH4I+h8dP4mFFFFaEBRRRQAUUUUAFFFFAH/9H8Y6KKK/WD4sKKKKACiiigAooooAK4PxV/x+xf9c/6mu8rD1TRRqcyTGby9q7cbc98+teXm+GnVoOFNXZ2YGrGFTmlseb0prtP+ETT/n5P/fH/ANek/wCETT/n5P8A3x/9evkv7CxX8v4o9v8AtGj3/M4ul612n/CJp/z8n/vj/wCvR/wiaf8APyf++P8A69H9hYr+X8UH9o0e/wCZxdPWQqa7H/hE0/5+T/3x/wDXpP8AhE0/5+T/AN8f/Xo/sLFfy/ig/tGj3/MzNO1q+0+RXtJ2jZDkYPH5V6Np/wAULxQI9VhFwP76/K//ANf8c1xo8JqOl0f++P8A69O/4RUf8/R/74/+vVxybFraP4r/ADJeYUe/5nW6t8Sp5IzBo8bW4YYaVzl8eg7CvM7nUJJmZ3Yszckk5Jre/wCEVH/P0f8Avj/69J/wia/8/R/74/8Ar0pZLi3vH8V/mNZhR7/mcc8hY1HXa/8ACJp/z8n/AL4/+vSf8Imn/Pyf++P/AK9T/YWK/l/FD/tGj3/M4uiu0/4RNP8An5P/AHx/9ej/AIRNP+fk/wDfH/16P7CxX8v4oP7Ro9/zOLortf8AhE0/5+T/AN8f/XpP+ETT/n5P/fH/ANej+wsV/L+KD+0aPf8AM4unDpXZ/wDCJp/z8n/vj/69H/CKJ/z8n/vj/wCvR/YWK/l/FB/aNHv+Z01l/wAecH/XNf5CrNRwx+TDHFnOxQufXAxUlffUlaKTPmpu7bCiiirJCiiigAooooAKKKKAP//S/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9P8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//1Pxjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//V/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9b8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//1/xjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//Q/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9H8Y6KKK/WD4sKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooA//0vxjooor9YPiwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigD//T/GOiiiv1g+LCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9k=
# Author: DroidThug
# Description: Smart one-tap scriptlet for findmykindle (install, pair, preset, toggle)
# DontUseFBInk
set -eu

EXT_DIR="/mnt/us/extensions/kindle_findmy"
CTRL="${EXT_DIR}/bin/control.sh"
PAIR="${EXT_DIR}/bin/pair_server.sh"
SETTINGS="${EXT_DIR}/settings.conf"
SEED_LOCAL="/var/local/findmy_seed.txt"
SEED_USB="/mnt/us/findmy_seed.txt"
KEY_USB="/mnt/us/haystack.key"
BIN="/mnt/us/haystack_beacon"
ENABLED_FLAG="${EXT_DIR}/enabled"

say() {
    echo "$1"
    if command -v eips >/dev/null 2>&1; then
        eips 2 "${2:-30}" "$1" >/dev/null 2>&1 || true
    fi
}

clear_line() {
    if command -v eips >/dev/null 2>&1; then
        eips 2 "$1" "                                              " >/dev/null 2>&1 || true
    fi
}

has_credential() {
    [ -s "$SEED_LOCAL" ] || [ -s "$SEED_USB" ] || [ -s "$KEY_USB" ]
}

is_running() {
    [ -f "$ENABLED_FLAG" ] || pidof haystack_beacon >/dev/null 2>&1
}

batt_pct() {
    cat /sys/class/power_supply/bd71827_bat/capacity 2>/dev/null || echo "?"
}

do_install() {
    if [ ! -f "$BIN" ]; then
        say "findmykindle: missing $BIN" 30
        say "Copy release files to /mnt/us/ first." 32
        exit 1
    fi
    chmod +x "$BIN" 2>/dev/null || true
    if [ -f "$CTRL" ]; then
        chmod +x "$CTRL" 2>/dev/null || true
    fi
    if [ -f "$PAIR" ]; then
        chmod +x "$PAIR" 2>/dev/null || true
    fi
    if [ ! -f "$CTRL" ]; then
        say "findmykindle: missing extension in $EXT_DIR" 30
        exit 1
    fi
    # Move any USB-staged seed off /mnt/us/ into /var/local/ (0600)
    if [ -s "$SEED_USB" ] && [ ! -s "$SEED_LOCAL" ]; then
        umask 077
        cp "$SEED_USB" "${SEED_LOCAL}.tmp"
        chmod 600 "${SEED_LOCAL}.tmp"
        mv "${SEED_LOCAL}.tmp" "$SEED_LOCAL"
        rm -f "$SEED_USB"
    fi
    say "findmykindle: installed OK" 30
}

do_pair() {
    if [ ! -x "$PAIR" ]; then
        say "findmykindle: pair_server.sh missing" 30
        exit 1
    fi
    exec /bin/sh "$PAIR"
}

do_preset() {
    burst="${1:-60}"
    wake="${2:-900}"
    if [ ! -x "$CTRL" ]; then
        say "findmykindle: not installed" 30
        exit 1
    fi
    /bin/sh "$CTRL" set-preset "$burst" "$wake"
    say "findmykindle: preset ${burst}s / ${wake}s" 30
}

do_status() {
    b="$(batt_pct)"
    if is_running; then
        say "findmykindle: ON (batt ${b}%)" 30
    else
        say "findmykindle: OFF (batt ${b}%)" 30
    fi
    if [ -f "$SETTINGS" ]; then
        grep -E '^(BURST_S|WAKE_INTERVAL_S)=' "$SETTINGS" 2>/dev/null || true
    fi
}

do_toggle() {
    b="$(batt_pct)"
    clear_line 30
    clear_line 32
    if is_running; then
        /bin/sh "$CTRL" stop
        say "findmykindle: STOPPED (batt ${b}%)" 30
    else
        /bin/sh "$CTRL" start-burst
        say "findmykindle: ENABLED (batt ${b}%)" 30
    fi
}

do_menu() {
    while true; do
        b="$(batt_pct)"
        if is_running; then
            st="ON"
        else
            st="OFF"
        fi
        preset="60s / 900s"
        if [ -f "$SETTINGS" ]; then
            bs="$(grep '^BURST_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 60)"
            ws="$(grep '^WAKE_INTERVAL_S=' "$SETTINGS" 2>/dev/null | cut -d= -f2 || echo 900)"
            preset="${bs}s / ${ws}s"
        fi
        clear 2>/dev/null || true
        echo "=================================="
        echo "  findmykindle   [${st}]"
        echo "  Battery: ${b}%   Preset: ${preset}"
        echo "=================================="
        echo "  1) Enable / Disable (Toggle)"
        echo "  2) Receive Key (Pairing Server)"
        echo "  3) Burst Preset"
        echo "  4) Install / Repair"
        echo "  5) Status"
        echo "  0) Exit"
        echo "=================================="
        printf "Choose [0-5]: "
        read -r choice || break
        case "$choice" in
            1)
                echo ""
                do_toggle || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            2)
                echo ""
                if /bin/sh "$PAIR"; then
                    exit 0
                else
                    printf "\nPress Enter..."
                    read -r _ || true
                fi
                ;;
            3)
                echo ""
                echo "  1) 30s / 5m  (Fast)"
                echo "  2) 60s / 15m (Balanced)"
                echo "  3) 60s / 30m (Battery Saver)"
                printf "Preset [1-3]: "
                read -r pchoice || true
                case "$pchoice" in
                    1) do_preset 30 300 || true ;;
                    2) do_preset 60 900 || true ;;
                    3) do_preset 60 1800 || true ;;
                esac
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            4)
                echo ""
                do_install || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            5)
                echo ""
                do_status || true
                printf "\nPress Enter..."
                read -r _ || true
                ;;
            0|q|Q)
                break
                ;;
        esac
    done
}

KTERM="/mnt/us/extensions/kterm/bin/kterm"
ACTION="${1:-auto}"
case "$ACTION" in
    menu)
        do_menu
        ;;
    install)
        do_install
        ;;
    pair)
        do_pair
        ;;
    preset)
        do_preset "${2:-60}" "${3:-900}"
        ;;
    status)
        do_status
        ;;
    toggle)
        do_toggle
        ;;
    auto)
        if [ -x "$KTERM" ] && [ ! -t 1 ]; then
            exec "$KTERM" -e "/bin/sh $0 menu" -k 1 -o U -s 7
        fi
        if [ ! -x "$CTRL" ] || [ ! -f "$BIN" ]; then
            do_install
        fi
        if ! has_credential; then
            do_pair
        fi
        do_toggle
        ;;
    *)
        echo "Usage: $0 [auto|menu|install|pair|preset <burst_s> <wake_s>|status|toggle]"
        exit 1
        ;;
esac
