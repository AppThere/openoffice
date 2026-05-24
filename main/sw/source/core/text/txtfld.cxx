/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


#include "hintids.hxx"
#include <fmtfld.hxx>
#include <txtfld.hxx>
#include <charfmt.hxx>

#include "viewsh.hxx"	// NewFldPortion, GetDoc()
#include "doc.hxx"		// NewFldPortion, GetSysFldType()
#include "rootfrm.hxx"	// Info about virt. PageNumber
#include "pagefrm.hxx"	// NewFldPortion, GetVirtPageNum()
#include "ndtxt.hxx"	// NewNumberPortion, pHints->GetNum()
#include "fldbas.hxx"	// SwField
#include "viewopt.hxx"	// SwViewOptions
#include "flyfrm.hxx"	// IsInBody()
#include "viewimp.hxx"
#include "txtatr.hxx"	// SwTxtFld
#include "txtcfg.hxx"
#include "swfont.hxx"	// NewFldPortion, new SwFont
#include "fntcache.hxx"	// NewFldPortion, SwFntAccess
#include "porfld.hxx"
#include "porftn.hxx"	// NewExtraPortion
#include "porref.hxx"	// NewExtraPortion
#include "portox.hxx"	// NewExtraPortion
#include "porhyph.hxx"	// NewExtraPortion
#include "porfly.hxx"	// NewExtraPortion
#include "itrform2.hxx"	// SwTxtFormatter
#include "chpfld.hxx"
#include "dbfld.hxx"
#include "expfld.hxx"
#include "docufld.hxx"
#include "pagedesc.hxx"	// NewFldPortion, GetNum()
#include <pormulti.hxx>	// SwMultiPortion
#include "fmtmeta.hxx"	// lcl_NewMetaPortion


#ifndef _REFFLD_HXX
#include "reffld.hxx"
#endif
#ifndef _FLDDAT_HXX
#include "flddat.hxx"
#endif


/*************************************************************************
 * SwTxtFormatter::NewFldPortion()
 *************************************************************************/




/*************************************************************************
 * SwTxtFormatter::NewExtraPortion()
 *************************************************************************/


/*************************************************************************
 * SwTxtFormatter::NewNumberPortion()
 *************************************************************************/



/* vim: set noet sw=4 ts=4: */
